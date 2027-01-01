//! What the calendars lend for a frame, and the reminders that are due.

use std::fmt;

use super::Calendars;
use crate::calendar::agenda::{Agenda, Plan};
use crate::calendar::clock::Clock;
use crate::calendar::date::Timestamp;
use crate::calendar::join::{self, JoinLink};
use crate::calendar::reminders::{self, ReminderId};
use crate::pages::CalendarState;
use crate::pages::calendar::{Planner, Standing, Syncing};

/// The agendas of one frame, for the models to borrow from.
pub struct Lent<'a> {
    calendars: &'a Calendars,
    agendas: Option<Agendas<'a>>,
}

struct Agendas<'a> {
    week: Agenda<'a>,
    page: Agenda<'a>,
}

impl Lent<'_> {
    /// What the calendar page is lent. `None` until the calendars have
    /// been read.
    pub fn planner(&self) -> Option<Planner<'_>> {
        let agendas = self.agendas.as_ref()?;
        Some(Planner {
            agenda: &agendas.page,
            zone: &self.calendars.zone,
            order: self.calendars.order,
            calendars: &self.calendars.listed,
            notice: self.calendars.notice(),
            sync: self.calendars.syncing(),
        })
    }

    /// The same calendars as the home page sees them: this week.
    pub fn state(&self) -> CalendarState<'_> {
        // Without a calendar there is no agenda to wait for.
        if self.calendars.is_empty() {
            return CalendarState::None;
        }
        let Some(agendas) = &self.agendas else {
            return CalendarState::Loading;
        };
        let listed = &self.calendars.listed;
        let is_loading = |listed: &_| matches!(listed, Standing::Loading);
        if agendas.week.entries().is_empty()
            && listed.iter().any(|listed| is_loading(&listed.standing))
        {
            CalendarState::Loading
        } else {
            CalendarState::Ready {
                agenda: &agendas.week,
                failure: self.calendars.failures.values().next().copied(),
            }
        }
    }
}

/// A reminder to show.
#[derive(Clone, PartialEq, Eq)]
pub struct DueReminder {
    pub id: ReminderId,
    pub title: String,
    pub start: Timestamp,
    pub all_day: bool,
    /// The way into the meeting, when there is one.
    pub link: Option<JoinLink>,
}

/// Without the title, which is the user's.
impl fmt::Debug for DueReminder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DueReminder")
            .field("id", &self.id)
            .field("start", &self.start)
            .finish_non_exhaustive()
    }
}

impl Calendars {
    /// Whether something is being fetched, and when something last was,
    /// on the user's clock.
    fn syncing(&self) -> Syncing {
        let states = self.listed.iter().filter_map(|it| {
            let feed = || self.feeds.as_ref()?.state(it.id);
            self.online.feed_of(it.id).or_else(feed)
        });
        let busy = states.clone().any(|state| state.busy || state.asked);
        let clock = Clock::new(&*self.zones, &self.zone_name);
        let updated = states.filter_map(|state| state.fetched).max();
        Syncing {
            busy,
            updated: updated.map(|at| clock.local(at).time()),
        }
    }

    /// The agendas for this frame.
    pub fn lend(&self) -> Lent<'_> {
        let agendas = self.plans.as_ref().map(|plans| Agendas {
            week: plans.week.agenda(),
            page: plans.far.as_ref().unwrap_or(&plans.near).agenda(),
        });
        Lent {
            calendars: self,
            agendas,
        }
    }

    /// The reminders to show at `now`. Each comes back until it is marked
    /// with [`Calendars::shown`] or [`Calendars::snooze`].
    pub fn due(&self, now: Timestamp) -> Vec<DueReminder> {
        let Some(near) = self.plans.as_ref().map(|plans| &plans.near) else {
            return Vec::new();
        };
        let agenda = Plan::agenda(near);
        let due = reminders::read(&agenda, &self.reminders, now).due;
        due.into_iter()
            .map(|pending| DueReminder {
                id: pending.id,
                title: pending.entry.event.summary.clone(),
                start: pending.entry.start,
                all_day: pending.entry.all_day,
                link: join::find(pending.entry.event),
            })
            .collect()
    }

    /// The reminder was shown.
    pub fn shown(&mut self, id: ReminderId) {
        self.reminders.mark(id);
    }

    /// The reminder is to come back at `until`.
    pub fn snooze(&mut self, id: ReminderId, until: Timestamp) {
        self.reminders.snooze(id, until);
    }
}
