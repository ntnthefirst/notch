//! What the calendar knows about an event, wherever it came from: a feed or
//! the user's own entry.

use std::fmt;

use super::date::{Date, DateTime, Span, Timestamp};
use super::rrule::Rule;

/// The zone a clock reading is in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ZoneRef {
    /// No zone: the same reading on the clock wherever the viewer is.
    Floating,
    Utc,
    /// A zone by name, Windows or IANA.
    Named(String),
}

/// A reading of the clock in a zone.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ZonedTime {
    pub local: DateTime,
    pub zone: ZoneRef,
}

/// A point in a calendar: a whole day, or a time.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum When {
    Day(Date),
    Time(ZonedTime),
}

/// When an event takes place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventTime {
    /// Whole days, from `start` up to but not including `end`, the same
    /// days in every zone.
    AllDay { start: Date, end: Date },
    /// From one clock reading to another. An event that only has a start
    /// ends when it starts.
    Timed { start: ZonedTime, end: ZonedTime },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Confirmed,
    Tentative,
    Cancelled,
}

/// That something is to be done, not attended, and whether it has been.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Open,
    Done,
}

/// How an event repeats.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recurrence {
    pub rule: Option<Rule>,
    /// Occurrences on top of those of the rule.
    pub extra: Vec<When>,
    /// Occurrences that do not take place.
    pub excluded: Vec<When>,
}

impl Recurrence {
    pub fn is_empty(&self) -> bool {
        self.rule.is_none() && self.extra.is_empty()
    }
}

/// When to remind the user of an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reminder {
    /// This long after an occurrence starts, or after it ends. Negative
    /// means before.
    Relative { offset: Span, from_end: bool },
    /// At one instant, whatever the occurrence.
    At(Timestamp),
}

impl Reminder {
    /// A reminder this long before an occurrence starts.
    pub fn before_start(lead: Span) -> Self {
        Self::Relative {
            offset: -lead,
            from_end: false,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Event {
    /// What ties the parts of one event together: a repeating event and
    /// the occurrences that were moved share it.
    pub uid: String,
    pub summary: String,
    pub location: String,
    pub description: String,
    pub url: String,
    pub time: EventTime,
    pub recurrence: Recurrence,
    /// Set on an event that replaces one occurrence of the repeating event
    /// with the same `uid`: the start that occurrence had.
    pub recurrence_id: Option<When>,
    pub status: Status,
    /// The event does not make its owner busy.
    pub transparent: bool,
    /// Counts the revisions of the event.
    pub sequence: u32,
    pub reminders: Vec<Reminder>,
    /// Set on a to-do.
    pub task: Option<Task>,
}

/// Leaves out everything somebody wrote: the title, the place, the
/// description, the link and the identifier. An event that ends up in a log
/// by accident then gives nothing away.
impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Event")
            .field("time", &self.time)
            .field("repeats", &!self.recurrence.is_empty())
            .field("status", &self.status)
            .field("reminders", &self.reminders.len())
            .finish_non_exhaustive()
    }
}

impl Event {
    /// A confirmed event at the given time with a title and nothing else.
    pub fn new(uid: String, summary: String, time: EventTime) -> Self {
        Self {
            uid,
            summary,
            location: String::new(),
            description: String::new(),
            url: String::new(),
            time,
            recurrence: Recurrence::default(),
            recurrence_id: None,
            status: Status::Confirmed,
            transparent: false,
            sequence: 0,
            reminders: Vec::new(),
            task: None,
        }
    }

    pub fn is_open_task(&self) -> bool {
        self.task == Some(Task::Open)
    }

    pub fn is_all_day(&self) -> bool {
        matches!(self.time, EventTime::AllDay { .. })
    }
}
