//! Takes in what the thread brought back.

use std::sync::Arc;

use super::{Kept, ids};
use crate::accounts::discover::Seen;
use crate::accounts::saved::{Account, Linked};
use crate::accounts::shelf::Shelf;
use crate::accounts::sync;
use crate::accounts::worker::Done;
use crate::app::calendar::Calendars;
use crate::app::calendar::desk::Job;
use crate::calendar::date::Timestamp;
use crate::calendar::event::Event;
use crate::calendar::sync::Failure;
use crate::strings::Text;
use crate::theme::calendar::COLOURS;

impl Calendars {
    /// Picks up what is ready. Returns whether there was anything.
    pub(in crate::app::calendar) fn arrived(&mut self, now: Timestamp) -> bool {
        let all = self.online.take();
        let any = !all.is_empty();
        for done in all {
            match self.online.joining.take() {
                Some(joining) if joining.ticket == done.ticket => match done.listed {
                    Ok((_, seen)) => self.joined(joining.account, seen),
                    Err(failure) => self.online.refused = Some(failure),
                },
                joining => {
                    self.online.joining = joining;
                    self.synced(done, now);
                }
            }
        }
        any
    }

    /// The server took the name and the password: the account is there, with
    /// every calendar on.
    fn joined(&mut self, mut account: Account, seen: Vec<Seen>) {
        if seen.is_empty() {
            self.online.refused = Some(Failure::NotACalendar);
            return;
        }
        for (at, seen) in seen.into_iter().enumerate() {
            let mut linked = link(seen, at);
            linked.calendar = self.put_on(&linked);
            account.calendars.push(linked);
        }
        self.online
            .states
            .insert(account.id, super::State::default());
        self.online.accounts.all.push(account);
        self.save_accounts();
    }

    /// Gives a calendar of an account a place among the others.
    pub(super) fn put_on(&mut self, linked: &Linked) -> Option<u32> {
        let store = Arc::make_mut(&mut self.store);
        let id = store.subscribe(&linked.name, linked.colour).ok()?;
        let kept = Kept {
            shelf: Arc::new(Shelf::default()),
            since: self.online.tickets,
        };
        self.online.shelves.insert(id, kept);
        Some(id)
    }

    fn synced(&mut self, done: Done, now: Timestamp) {
        let Some(state) = self.online.states.get_mut(&done.account) else {
            return;
        };
        if state.ticket != done.ticket {
            return;
        }
        state.feed.busy = false;
        state.feed.tried = Some(now);
        let mut failure = None;
        match done.listed {
            Ok((home, seen)) => {
                state.home = Some(home);
                if self.relist(done.account, seen) {
                    self.save_accounts();
                }
            }
            Err(error) => {
                failure = Some(error);
                let accounts = self.online.accounts.all.iter();
                let mine = accounts.filter(|account| account.id == done.account);
                self.failures
                    .extend(mine.flat_map(ids).map(|calendar| (calendar, error)));
            }
        }
        for (calendar, result) in done.calendars {
            failure = failure.or(result.failure);
            self.take_in(calendar, done.ticket, result, now);
        }
        if let Some(state) = self.online.states.get_mut(&done.account) {
            state.failure = failure;
            if failure.is_some() {
                state.feed.failures = state.feed.failures.saturating_add(1);
            } else {
                state.feed.failures = 0;
                state.feed.fetched = Some(now);
            }
        }
    }

    /// Takes in the list of calendars a server has now. One that is new there
    /// waits for the user to put it on, and one that is gone stays for as
    /// long as it is on. Returns whether anything is different.
    fn relist(&mut self, account: u32, seen: Vec<Seen>) -> bool {
        let mut accounts = self.online.accounts.all.iter_mut();
        let Some(account) = accounts.find(|known| known.id == account) else {
            return false;
        };
        let before = account.calendars.clone();
        account.calendars.retain(|linked| {
            linked.calendar.is_some() || seen.iter().any(|seen| seen.is_at(&linked.url))
        });
        for seen in seen {
            let at = account.calendars.len();
            let known = account.calendars.iter_mut();
            match known.into_iter().find(|known| seen.is_at(&known.url)) {
                Some(known) => {
                    known.url = seen.url;
                    known.writable = seen.writable;
                }
                None => account.calendars.push(link(seen, at)),
            }
        }
        account.calendars != before
    }

    /// Takes in what came of one calendar.
    fn take_in(&mut self, calendar: u32, ticket: u64, done: sync::Done, now: Timestamp) {
        let Some(kept) = self.online.shelves.get_mut(&calendar) else {
            return;
        };
        if kept.since >= ticket {
            return;
        }
        match done.failure {
            Some(failure) => self.failures.insert(calendar, failure),
            None => self.failures.remove(&calendar),
        };
        let is_new = done
            .mark
            .as_ref()
            .is_some_and(|mark| *mark != kept.shelf.mark);
        if done.changes.is_empty() && !is_new {
            return;
        }
        let shelf = Arc::make_mut(&mut kept.shelf);
        let shown = shelf.apply(done.changes);
        if let Some(mark) = done.mark {
            shelf.mark = mark;
        }
        if !shown.uids.is_empty() {
            self.revision += 1;
            let store = Arc::make_mut(&mut self.store);
            // A shelf belongs to a calendar that is in the store.
            let _ = store.amend(calendar, &shown.uids, shown.events, shown.zones);
        }
        // First the user's own events, then the file they come out of.
        self.rescue(shown.rescued, now);
        self.save_shelf(calendar);
    }

    /// Keeps what the user wrote and the server did not take as events of
    /// their own, with a word about why.
    pub(super) fn rescue(&mut self, events: Vec<Event>, now: Timestamp) {
        if events.is_empty() {
            return;
        }
        let note = Text::AccountKeptNote.get(self.lang);
        let store = Arc::make_mut(&mut self.store);
        let mut kept = Ok(());
        for mut event in events {
            event.description = match event.description.trim() {
                "" => note.to_owned(),
                before => format!("{before}\n\n{note}"),
            };
            kept = kept.and(store.adopt(event));
        }
        self.revision += 1;
        self.save(now);
        let told = Text::AccountChangeKept.get(self.lang);
        self.tell(
            kept.map_or_else(|error| error.sentence(self.lang), |()| told),
            now,
        );
    }

    pub(super) fn save_shelf(&mut self, calendar: u32) {
        if let Some(kept) = self.online.shelves.get(&calendar) {
            self.desk
                .send(Job::SaveShelf(calendar, Arc::clone(&kept.shelf)));
        }
    }

    /// Writes the accounts, and the list their calendars are in too.
    pub(super) fn save_accounts(&mut self) {
        self.save_list();
        if !self.is_locked {
            self.desk
                .send(Job::SaveAccounts(self.online.accounts.clone()));
        }
    }
}

/// A calendar the server has, off. Without a colour of its own it gets one
/// by its place.
fn link(seen: Seen, at: usize) -> Linked {
    let next = u8::try_from((at + 1) % COLOURS.len()).unwrap_or(0);
    Linked {
        url: seen.url,
        name: seen.name,
        colour: seen.colour.unwrap_or(next),
        writable: seen.writable,
        calendar: None,
    }
}
