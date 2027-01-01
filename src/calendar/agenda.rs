//! What the viewer has on: the occurrences of every calendar over a stretch
//! of days, on the viewer's clock.
//!
//! An [`Agenda`] is built once for the days in view and then answers
//! without any zone data: what a day shows, which days have something on,
//! what comes next and which reminders are due.

mod day;
mod plan;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_day;

pub use day::{DayPart, Dots, Due, Item, Phase};
pub use plan::Plan;

use std::ops::Range;

use super::clock::Clock;
use super::date::{Date, DateTime, Timestamp};
use super::event::{Event, EventTime};
use super::limits::{MAX_AGENDA_DAYS, MAX_CALENDAR_OCCURRENCES};
use super::rrule::{OccurrenceTime, occurrences};
use super::zone::{FixedZones, Layered, NamedZones, Zones};

/// Which calendar something is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CalendarId {
    /// The user's own events.
    Own,
    /// A calendar subscribed to, by its number in the store.
    Subscribed(u32),
}

/// The events of one calendar, as an agenda takes them in.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub calendar: CalendarId,
    /// Which colour of the palette the calendar has.
    pub colour: u8,
    pub events: &'a [Event],
    /// The zones the calendar defines for itself, used for the names the
    /// system does not know.
    pub zones: Option<&'a NamedZones>,
}

/// One occurrence in an agenda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub calendar: CalendarId,
    pub colour: u8,
    pub event: &'a Event,
    /// Whole days rather than times.
    pub all_day: bool,
    /// From when to when. Whole days run from the start of their first day
    /// for the viewer to the start of the day after their last.
    pub start: Timestamp,
    pub end: Timestamp,
    /// The same two on the viewer's clock.
    pub local_start: DateTime,
    pub local_end: DateTime,
}

pub struct Agenda<'a> {
    first: Date,
    /// The instants at which the days start for the viewer, and the one at
    /// which the last day ends: one more than there are days.
    bounds: Vec<Timestamp>,
    /// In the order they start, whole days before the times of their day.
    entries: Vec<Entry<'a>>,
}

impl<'a> Agenda<'a> {
    /// The agenda of `days` days from `first`, at most [`MAX_AGENDA_DAYS`],
    /// for a viewer in the zone named `viewer`.
    ///
    /// Zone names are looked up in `zones` first, then in what a calendar
    /// defines itself, then read as a plain offset such as `+02:00`.
    pub fn build(
        sources: &[Source<'a>],
        zones: &dyn Zones,
        viewer: &str,
        first: Date,
        days: u32,
    ) -> Self {
        let days = i64::from(days.min(MAX_AGENDA_DAYS));
        let fixed = FixedZones;
        let plain = Layered {
            first: zones,
            then: &fixed,
        };
        let clock = Clock::new(&plain, viewer);
        let stretch = first..first.add_days(days);
        let mut entries = Vec::new();
        for source in sources {
            let Some(own) = source.zones else {
                add(&mut entries, source, &clock, stretch.clone());
                continue;
            };
            let known = Layered {
                first: zones,
                then: own,
            };
            let all = Layered {
                first: &known,
                then: &fixed,
            };
            add(
                &mut entries,
                source,
                &clock.with_zones(&all),
                stretch.clone(),
            );
        }
        entries.sort_by_key(|entry| (entry.start, !entry.all_day));
        Self {
            first,
            bounds: (0..=days)
                .map(|day| clock.day_start(first.add_days(day)))
                .collect(),
            entries,
        }
    }

    /// The first day of the agenda.
    pub fn first_day(&self) -> Date {
        self.first
    }

    /// How many days the agenda covers.
    pub fn day_count(&self) -> usize {
        self.bounds.len().saturating_sub(1)
    }

    /// Everything in the agenda, in the order it starts.
    pub fn entries(&self) -> &[Entry<'a>] {
        &self.entries
    }

    /// The day of the agenda an instant falls on for the viewer, or `None`
    /// for an instant outside it.
    pub fn day_at(&self, at: Timestamp) -> Option<Date> {
        let started = self.bounds.partition_point(|bound| *bound <= at);
        let day = started
            .checked_sub(1)
            .filter(|day| *day < self.day_count())?;
        Some(self.first.add_days(i64::try_from(day).ok()?))
    }

    /// When a day of the agenda starts and ends for the viewer.
    fn bounds_of(&self, day: Date) -> Option<Range<Timestamp>> {
        let index = usize::try_from(day.days_since(self.first)).ok()?;
        Some(*self.bounds.get(index)?..*self.bounds.get(index + 1)?)
    }
}

fn add<'a>(entries: &mut Vec<Entry<'a>>, source: &Source<'a>, clock: &Clock, days: Range<Date>) {
    let mut found = occurrences(source.events, clock, days.clone());
    // What is still to be done stays, however long ago it was due.
    for task in source.events.iter().filter(|event| event.is_open_task()) {
        let due = match &task.time {
            EventTime::AllDay { start, .. } => *start,
            EventTime::Timed { start, .. } => start.local.date(),
        };
        if due > days.start {
            continue;
        }
        // Around its own day: on the viewer's clock it may be the one
        // before or after.
        let around = due.add_days(-1)..due.add_days(2);
        let old = occurrences(std::slice::from_ref(task), clock, around);
        found.extend(old.into_iter().filter(|old| match &old.time {
            OccurrenceTime::AllDay { end, .. } => *end <= days.start,
            OccurrenceTime::Timed { end, .. } => *end < clock.day_start(days.start),
        }));
    }
    let room = MAX_CALENDAR_OCCURRENCES.saturating_sub(entries.len());
    entries.extend(found.into_iter().take(room).map(|found| {
        let (all_day, start, end, local_start, local_end) = match found.time {
            OccurrenceTime::AllDay { start, end } => (
                true,
                clock.day_start(start),
                clock.day_start(end),
                start.midnight(),
                end.midnight(),
            ),
            OccurrenceTime::Timed { start, end } => {
                (false, start, end, clock.local(start), clock.local(end))
            }
        };
        Entry {
            calendar: source.calendar,
            colour: source.colour,
            event: found.event,
            all_day,
            start,
            end,
            local_start,
            local_end,
        }
    }));
}
