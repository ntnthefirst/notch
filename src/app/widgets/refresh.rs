//! Keeping the data of the widgets up to date while they are wanted.

use super::WidgetSources;
use crate::calendar::date::DateTime;
use crate::net::FetchError;
use crate::system::meters::{Meters, health};
use crate::theme::widgets::{LOCAL_REFRESH_DEFAULT_MS, REFRESH_DEFAULT_MS};
use crate::widgets::local::countdown::{self, Moment};
use crate::widgets::local::system;
use crate::widgets::model::Source;
use crate::widgets::source::{Job, Schedule, SourceError};

/// The moment of a countdown, from the clock on the wall.
fn moment(local: DateTime) -> Option<Moment> {
    let (date, time) = (local.date(), local.time());
    Moment::new(
        date.year(),
        u32::from(date.month()),
        u32::from(date.day()),
        u32::from(time.hour()),
        u32::from(time.minute()),
        u32::from(time.second()),
    )
}

impl WidgetSources {
    /// Reads and asks what is due, while the widgets are wanted. Returns
    /// whether a card changed, and when to call again.
    pub fn tick(
        &mut self,
        now_ms: u64,
        local: DateTime,
        meters: &dyn Meters,
    ) -> (bool, Option<u64>) {
        if !self.wanted {
            return (false, None);
        }
        let changed = self.read_local(now_ms, local, meters);
        self.ask_servers(now_ms);
        (changed, self.next_due())
    }

    fn read_local(&mut self, now_ms: u64, local: DateTime, meters: &dyn Meters) -> bool {
        let mut changed = false;
        // One look at the computer serves every widget that asks.
        let mut look = None;
        for card in &mut self.board.cards {
            let id = &card.widget.id;
            if self.stale.contains(id) || self.due.get(id).is_some_and(|due| now_ms < *due) {
                continue;
            }
            let data = match &card.widget.source {
                Some(Source::Countdown(to)) => moment(local).map(|now| countdown::data(to, now)),
                Some(Source::System) => {
                    let meter = &mut self.meter;
                    let health = look.get_or_insert_with(|| health(meters, meter));
                    Some(system::data(health))
                }
                _ => continue,
            };
            let every = card.widget.refresh_ms.unwrap_or(LOCAL_REFRESH_DEFAULT_MS);
            self.due.insert(id.clone(), now_ms.saturating_add(every));
            changed |= card.data != data;
            card.data = data;
            card.good_ms = Some(now_ms);
        }
        changed
    }

    fn ask_servers(&mut self, now_ms: u64) {
        let mut jobs = Vec::new();
        for card in &self.board.cards {
            let (id, Some(source)) = (&card.widget.id, &card.widget.source) else {
                continue;
            };
            let Source::Https(url) = source else {
                continue;
            };
            if self.stale.contains(id) {
                continue;
            }
            let every = card.widget.refresh_ms.unwrap_or(REFRESH_DEFAULT_MS);
            let known = self.schedules.get(id).is_some_and(|(old, _)| old == source);
            if !known {
                let fresh = (source.clone(), Schedule::new(every));
                self.schedules.insert(id.clone(), fresh);
            }
            if let Some((_, schedule)) = self.schedules.get_mut(id)
                && schedule.is_due(now_ms)
            {
                schedule.started();
                jobs.push(Job {
                    tag: (id.clone(), url.as_str().to_owned()),
                    url: url.clone(),
                });
            }
        }
        for job in jobs {
            let id = job.tag.0.clone();
            let sent = self.start().is_ok_and(|worker| worker.request(job));
            if !sent {
                let error = SourceError::Fetch(FetchError::Failed);
                self.answer(&id, Err(error), now_ms);
            }
        }
    }

    fn next_due(&self) -> Option<u64> {
        let shown = |id| self.board.card(id).is_some() && !self.stale.contains(id);
        let local = self
            .due
            .iter()
            .filter(|(id, _)| shown(id))
            .map(|(_, at)| *at);
        let servers = self
            .schedules
            .iter()
            .filter(|(id, (_, schedule))| shown(id) && schedule.is_due(u64::MAX))
            .map(|(_, (_, schedule))| schedule.due_ms());
        local.chain(servers).min()
    }

    /// Takes in the answers that have arrived. Returns whether a card
    /// changed.
    pub fn poll(&mut self, now_ms: u64) -> bool {
        let mut changed = false;
        while let Some(outcome) = self.worker.as_ref().and_then(|worker| worker.poll()) {
            let (id, url) = outcome.tag;
            // An answer for a source the widget no longer has is dropped.
            let current = self.schedules.get(&id).is_some_and(
                |(source, _)| matches!(source, Source::Https(asked) if asked.as_str() == url),
            );
            if current {
                self.answer(&id, outcome.result, now_ms);
                changed = true;
            }
        }
        changed
    }

    fn answer(
        &mut self,
        id: &crate::widgets::model::WidgetId,
        result: Result<crate::json::Value, SourceError>,
        now_ms: u64,
    ) {
        if let Some((_, schedule)) = self.schedules.get_mut(id) {
            match result {
                Ok(_) => schedule.succeeded(now_ms),
                Err(_) => schedule.failed(now_ms),
            }
        }
        let lang = self.lang;
        let Some(card) = self.board.cards.iter_mut().find(|c| &c.widget.id == id) else {
            return;
        };
        match result {
            Ok(data) => {
                card.data = Some(data);
                card.trouble = None;
                card.good_ms = Some(now_ms);
            }
            // The last data stays, with why it is not newer.
            Err(error) => card.trouble = Some(error.sentence(lang)),
        }
    }
}
