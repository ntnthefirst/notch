//! What the calendar page is lent for a frame. The app keeps it up to
//! date: see `src/app/calendar.rs`.

use std::fmt;

use crate::calendar::agenda::{Agenda, CalendarId, Entry};
use crate::calendar::date::{Time, Timestamp};
use crate::calendar::entry::DateOrder;
use crate::calendar::event::ZoneRef;
use crate::calendar::reminders::ReminderId;
use crate::calendar::sync::Failure;

/// The calendars, as far as the page shows them.
#[derive(Clone, Copy)]
pub struct Planner<'a> {
    /// The days around the one that is looked at. Days outside it are
    /// still being worked out: the page asks for them with
    /// [`Look`](super::CalendarEffect::Look).
    pub agenda: &'a Agenda<'a>,
    /// The zone the user is in, and how dates are written there: what a
    /// line that is typed is read against.
    pub zone: &'a ZoneRef,
    pub order: DateOrder,
    /// The calendars that were added by their link.
    pub calendars: &'a [Listed],
    pub notice: Option<Notice<'a>>,
    pub sync: Syncing,
}

/// How fetching the calendars stands, for the button that does it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Syncing {
    pub busy: bool,
    /// When something was last fetched, on the user's clock.
    pub updated: Option<Time>,
}

/// An event that wanted to be told about, and is.
#[derive(Clone, Copy)]
pub struct Reminder<'a> {
    pub id: &'a ReminderId,
    pub title: &'a str,
    pub start: Timestamp,
    /// It takes the whole day, so it has no moment to count down to.
    pub all_day: bool,
}

/// Without the title, which is the user's.
impl fmt::Debug for Reminder<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reminder")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Planner<'_> {
    /// Whether the user can change this event here: one of their own, or
    /// one that happens once in a calendar they may write in.
    pub fn may_change(&self, entry: &Entry<'_>) -> bool {
        let happens_once = entry.event.recurrence.is_empty() && entry.event.recurrence_id.is_none();
        entry.calendar == CalendarId::Own || self.writes(entry.calendar) && happens_once
    }

    /// Whether it is a calendar of an account that the user may write in.
    pub fn writes(&self, calendar: CalendarId) -> bool {
        let mut calendars = self.calendars.iter();
        calendars.any(|listed| CalendarId::Subscribed(listed.id) == calendar && listed.writes)
    }
}

/// Counts, and never what is in the calendar.
impl fmt::Debug for Planner<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Planner")
            .field("days", &self.agenda.day_count())
            .field("calendars", &self.calendars)
            .field("notice", &self.notice)
            .finish_non_exhaustive()
    }
}

/// A calendar that was added by its link. The link itself stays out of
/// the page.
#[derive(Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: u32,
    pub name: String,
    pub colour: u8,
    pub standing: Standing,
    /// It is a calendar of an account, and events in it can be changed.
    pub writes: bool,
}

impl fmt::Debug for Listed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Listed")
            .field("id", &self.id)
            .field("standing", &self.standing)
            .finish_non_exhaustive()
    }
}

/// How fetching a calendar stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// What is shown is what the calendar had not long ago.
    Fresh,
    /// It is being fetched, and nothing of it is there yet.
    Loading,
    /// It could not be refreshed: what is shown may be old.
    Failed(Failure),
}

/// What the page has to tell for a moment.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Notice<'a> {
    /// This was deleted, and can still be put back.
    Deleted(&'a str),
    /// A change could not be made or kept, in a sentence.
    Trouble(&'a str),
}

impl fmt::Debug for Notice<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Deleted(_) => f.write_str("Deleted(..)"),
            Self::Trouble(sentence) => f.debug_tuple("Trouble").field(sentence).finish(),
        }
    }
}
