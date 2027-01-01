//! What one day of an agenda shows, and what is going on at an instant.

use std::collections::HashSet;
use std::ops::Range;

use super::{Agenda, Entry};
use crate::calendar::date::{Date, Span, Timestamp};
use crate::calendar::event::{Event, Reminder, Status, Task};

/// Which part of an entry a day has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPart {
    /// All of it: it starts and ends on this day.
    Whole,
    /// It starts on this day and goes on after it.
    First,
    /// It started before this day and goes on after it.
    Middle,
    /// It started before this day and ends on it.
    Last,
}

/// Where an entry stands at an instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Past,
    /// Going on. `progress` runs from 0 at the start to 1 at the end.
    Current {
        progress: f32,
    },
    /// The first to start from now, in this long. Whole days are never
    /// next: they have no moment at which they begin.
    Next {
        starts_in: Span,
    },
    Later,
}

/// An entry as one day shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<'s, 'a> {
    pub entry: &'s Entry<'a>,
    pub part: DayPart,
    pub phase: Phase,
}

impl Item<'_, '_> {
    /// Shown without a time on this day: whole days, and the days in the
    /// middle of something longer.
    pub fn fills_day(&self) -> bool {
        self.entry.all_day || self.part == DayPart::Middle
    }
}

/// What is on one day, for the marks under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dots {
    pub day: Date,
    /// The colours of the calendars that have an event on it, each once.
    pub colours: Vec<u8>,
    /// How many events it has, and how many to-dos that are still open.
    pub events: usize,
    pub tasks: usize,
}

/// A reminder that is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Due<'s, 'a> {
    pub at: Timestamp,
    pub entry: &'s Entry<'a>,
}

impl<'a> Agenda<'a> {
    /// What a day shows: first what fills the day, then the rest in the
    /// order it starts. A day outside the agenda shows nothing.
    pub fn day(&self, day: Date, now: Timestamp) -> Vec<Item<'_, 'a>> {
        let Some(hours) = self.bounds_of(day) else {
            return Vec::new();
        };
        let next = self.next(now).map(|entry| entry.start);
        let mut items: Vec<Item<'_, 'a>> = self
            .entries
            .iter()
            .filter(|entry| covers(entry, &hours))
            .map(|entry| Item {
                entry,
                part: part(entry, &hours),
                phase: phase(entry, now, next),
            })
            .collect();
        // Something that goes on from the day before stands first among
        // the times, as if it started at midnight.
        items.sort_by_key(|item| (!item.fills_day(), item.entry.start.max(hours.start)));
        items
    }

    /// For every day of the agenda, the calendars that have something on.
    pub fn dots(&self) -> Vec<Dots> {
        let mut dots: Vec<Dots> = (0_i64..)
            .take(self.day_count())
            .map(|day| Dots {
                day: self.first.add_days(day),
                colours: Vec::new(),
                events: 0,
                tasks: 0,
            })
            .collect();
        let shown = self.entries.iter().filter(|entry| {
            let event = entry.event;
            event.status != Status::Cancelled && event.task != Some(Task::Done)
        });
        for entry in shown {
            for day in self.days_of(entry) {
                let Some(dots) = dots.get_mut(day) else {
                    continue;
                };
                if entry.event.task.is_some() {
                    dots.tasks += 1;
                    continue;
                }
                dots.events += 1;
                if !dots.colours.contains(&entry.colour) {
                    dots.colours.push(entry.colour);
                }
            }
        }
        dots
    }

    /// The to-dos of days before `today` that are still open, as that day
    /// shows them after its own.
    pub fn overdue(&self, today: Date) -> Vec<Item<'_, 'a>> {
        let late = self
            .entries
            .iter()
            .filter(|entry| entry.event.is_open_task() && entry.local_start.date() < today);
        late.map(|entry| Item {
            entry,
            part: DayPart::Whole,
            phase: Phase::Past,
        })
        .collect()
    }

    /// The first event with a time that starts after `now`. A to-do is
    /// nothing to be on time for.
    pub fn next(&self, now: Timestamp) -> Option<&Entry<'a>> {
        let started = self.entries.partition_point(|entry| entry.start <= now);
        self.entries
            .get(started..)?
            .iter()
            .find(|entry| !entry.all_day && entry.event.task.is_none())
    }

    /// The reminders of the entries that are due from `from` up to but not
    /// including `until`, in the order they are due.
    ///
    /// A reminder set for a fixed instant is due once, however often its
    /// event repeats. Reminders of whole days count from the start of the
    /// day for the viewer.
    pub fn reminders(&self, from: Timestamp, until: Timestamp) -> Vec<Due<'_, 'a>> {
        let mut due = Vec::new();
        let mut fixed: HashSet<(*const Event, Timestamp)> = HashSet::new();
        let wanted = |entry: &&Entry<'a>| entry.event.task != Some(Task::Done);
        for entry in self.entries.iter().filter(wanted) {
            for reminder in &entry.event.reminders {
                let at = match *reminder {
                    Reminder::Relative { offset, from_end } => {
                        let base = if from_end { entry.end } else { entry.start };
                        base.plus(offset)
                    }
                    Reminder::At(at) if fixed.insert((std::ptr::from_ref(entry.event), at)) => at,
                    Reminder::At(_) => continue,
                };
                if (from..until).contains(&at) {
                    due.push(Due { at, entry });
                }
            }
        }
        due.sort_by_key(|due| due.at);
        due
    }

    /// The days of the agenda an entry is on, counted from the first.
    fn days_of<'s>(&'s self, entry: &'s Entry<'a>) -> impl Iterator<Item = usize> + 's {
        let later = self.bounds.get(1..).unwrap_or_default();
        let first = later.partition_point(|bound| *bound <= entry.start);
        (first..self.day_count()).take_while(move |day| {
            match (self.bounds.get(*day), self.bounds.get(*day + 1)) {
                (Some(start), Some(end)) => covers(entry, &(*start..*end)),
                _ => false,
            }
        })
    }
}

/// Whether an entry is on at some point of a stretch of time. One without
/// a length still fills its instant.
fn covers(entry: &Entry, hours: &Range<Timestamp>) -> bool {
    entry.start < hours.end && (entry.end > hours.start || entry.start >= hours.start)
}

fn part(entry: &Entry, hours: &Range<Timestamp>) -> DayPart {
    match (entry.start >= hours.start, entry.end <= hours.end) {
        (true, true) => DayPart::Whole,
        (true, false) => DayPart::First,
        (false, false) => DayPart::Middle,
        (false, true) => DayPart::Last,
    }
}

fn phase(entry: &Entry, now: Timestamp, next: Option<Timestamp>) -> Phase {
    if now < entry.start {
        return if !entry.all_day && next == Some(entry.start) {
            Phase::Next {
                starts_in: entry.start.since(now),
            }
        } else {
            Phase::Later
        };
    }
    if now >= entry.end {
        return Phase::Past;
    }
    let length = entry.end.since(entry.start).as_seconds();
    let done = now.since(entry.start).as_seconds();
    Phase::Current {
        progress: (done as f64 / length as f64) as f32,
    }
}
