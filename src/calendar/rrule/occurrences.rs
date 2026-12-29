//! The times at which the events of a calendar take place: repeat rules,
//! extra and excluded dates and replaced occurrences, each event worked out
//! on the clock it is on itself.

use std::collections::HashMap;
use std::ops::Range;

use super::expand::expand_within;
use super::{End, Until};
use crate::calendar::clock::Clock;
use crate::calendar::date::{Date, DateTime, Span, Timestamp};
use crate::calendar::event::{Event, EventTime, Status, When, ZonedTime};
use crate::calendar::limits::{
    MAX_AGENDA_DAYS, MAX_CALENDAR_OCCURRENCES, MAX_RECURRENCE_DATES, MAX_TOTAL_PERIODS,
};

/// When one occurrence takes place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OccurrenceTime {
    /// Whole days, up to but not including `end`.
    AllDay { start: Date, end: Date },
    /// From one instant to another, or twice the same instant for an event
    /// without a length.
    Timed { start: Timestamp, end: Timestamp },
}

/// One time an event takes place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Occurrence<'a> {
    /// The event to show. For an occurrence that was moved or changed this
    /// is the event that replaces it, not the repeating one.
    pub event: &'a Event,
    pub time: OccurrenceTime,
}

/// The occurrences of the events of one calendar that touch `days`, days
/// on the viewer's clock, in the order they start.
///
/// An event with a `recurrence_id` replaces the occurrence of the event
/// with the same `uid` that would have started then. Cancelled events and
/// cancelled occurrences are left out.
///
/// The work is bounded whatever the events hold: no more than
/// [`MAX_AGENDA_DAYS`] days are looked at, and the rules of all events
/// together are followed through [`MAX_TOTAL_PERIODS`] periods at most.
pub fn occurrences<'a>(
    events: &'a [Event],
    clock: &Clock,
    days: Range<Date>,
) -> Vec<Occurrence<'a>> {
    occurrences_within(events, clock, days, MAX_TOTAL_PERIODS)
}

/// As [`occurrences`], following the rules through `budget` periods at
/// most.
pub(super) fn occurrences_within<'a>(
    events: &'a [Event],
    clock: &Clock,
    days: Range<Date>,
    budget: i64,
) -> Vec<Occurrence<'a>> {
    let last = days.start.add_days(i64::from(MAX_AGENDA_DAYS));
    let days = days.start..days.end.min(last);
    if days.is_empty() {
        return Vec::new();
    }
    let mut walk = Walk {
        clock,
        instants: clock.day_start(days.start)..clock.day_start(days.end),
        days,
        budget,
        found: Vec::new(),
    };
    let replaced = replaced(events);
    for event in events {
        if walk.found.len() >= MAX_CALENDAR_OCCURRENCES {
            break;
        }
        if event.status == Status::Cancelled {
            continue;
        }
        if event.recurrence_id.is_some() {
            walk.replacement(event);
            continue;
        }
        let replaced = replaced
            .get(event.uid.as_str())
            .map_or(&[][..], Vec::as_slice);
        match &event.time {
            EventTime::AllDay { start, end } => walk.whole_days(event, *start, *end, replaced),
            EventTime::Timed { start, end } => walk.timed(event, start, end, replaced),
        }
    }
    let Walk {
        mut found, clock, ..
    } = walk;
    found.sort_by_cached_key(|occurrence| match occurrence.time {
        OccurrenceTime::AllDay { start, .. } => (clock.day_start(start), false),
        OccurrenceTime::Timed { start, .. } => (start, true),
    });
    found
}

/// The starts that other events replace, by the `uid` of the event they
/// belong to. Events without one cannot be told apart and replace nothing.
fn replaced(events: &[Event]) -> HashMap<&str, Vec<&When>> {
    let mut replaced: HashMap<&str, Vec<&When>> = HashMap::new();
    for event in events {
        if let Some(start) = &event.recurrence_id
            && !event.uid.is_empty()
        {
            replaced.entry(event.uid.as_str()).or_default().push(start);
        }
    }
    replaced
}

struct Walk<'a, 'c, 'z> {
    clock: &'c Clock<'z>,
    days: Range<Date>,
    /// The same stretch as instants.
    instants: Range<Timestamp>,
    budget: i64,
    found: Vec<Occurrence<'a>>,
}

impl<'a> Walk<'a, '_, '_> {
    fn touches(&self, time: &OccurrenceTime) -> bool {
        match *time {
            OccurrenceTime::AllDay { start, end } => start < self.days.end && end > self.days.start,
            // An event without a length still fills its instant.
            OccurrenceTime::Timed { start, end } => {
                start < self.instants.end
                    && (end > self.instants.start || start >= self.instants.start)
            }
        }
    }

    fn add(&mut self, event: &'a Event, time: OccurrenceTime) {
        if self.touches(&time) {
            self.found.push(Occurrence { event, time });
        }
    }

    /// An event that stands in for one occurrence takes place once, at its
    /// own time.
    fn replacement(&mut self, event: &'a Event) {
        let time = match &event.time {
            EventTime::AllDay { start, end } => OccurrenceTime::AllDay {
                start: *start,
                end: (*end).max(start.add_days(1)),
            },
            EventTime::Timed { start, end } => {
                let begins = self.clock.instant(start);
                OccurrenceTime::Timed {
                    start: begins,
                    end: self.clock.instant(end).max(begins),
                }
            }
        };
        self.add(event, time);
    }

    fn whole_days(&mut self, event: &'a Event, start: Date, end: Date, replaced: &[&When]) {
        let recurrence = &event.recurrence;
        let length = end.days_since(start).max(1);
        let skipped = Named::collect(
            recurrence.excluded.iter().chain(replaced.iter().copied()),
            None,
        );
        let until = recurrence.rule.as_ref().and_then(|rule| match rule.end {
            End::Until(Until::Day(day)) => Some(day.midnight()),
            End::Until(Until::Local(reading)) => Some(reading),
            End::Until(Until::Utc(instant)) => Some(instant.utc()),
            End::Never | End::Count(_) => None,
        });
        let extra = recurrence.extra.iter().map(|when| match when {
            When::Day(day) => day.midnight(),
            When::Time(time) => time.local.date().midnight(),
        });
        // Every start from which the event still reaches into the window.
        let window = self.days.start.add_days(1 - length).midnight()..self.days.end.midnight();
        for reading in self.starts(event, start.midnight(), until, extra, window) {
            let day = reading.date();
            if !skipped.has(day, None) {
                let end = day.add_days(length);
                self.add(event, OccurrenceTime::AllDay { start: day, end });
            }
        }
    }

    fn timed(&mut self, event: &'a Event, start: &ZonedTime, end: &ZonedTime, replaced: &[&When]) {
        let (clock, zone, recurrence) = (self.clock, &start.zone, &event.recurrence);
        // An event that starts and ends on one clock keeps its hours on
        // that clock every time; one across two zones keeps its length.
        let on_one_clock = end.zone == *zone;
        let length = if on_one_clock {
            end.local.since(start.local)
        } else {
            clock.instant(end).since(clock.instant(start))
        };
        let length = length.max(Span::ZERO);
        let named = recurrence.excluded.iter().chain(replaced.iter().copied());
        let skipped = Named::collect(named, Some(clock));
        let until = recurrence.rule.as_ref().and_then(|rule| match rule.end {
            End::Until(Until::Day(day)) => Some(day.add_days(1).midnight().plus(Span::seconds(-1))),
            End::Until(Until::Local(reading)) => Some(reading),
            End::Until(Until::Utc(instant)) => Some(clock.reading(zone, instant)),
            End::Never | End::Count(_) => None,
        });
        let time = start.local.time();
        let extra = recurrence.extra.iter().map(|when| match when {
            When::Day(day) => day.at(time),
            When::Time(reading) => clock.reading(zone, clock.instant(reading)),
        });
        // The window on the event's own clock, with a day to spare on both
        // sides for the jumps of daylight saving. `add` drops whatever does
        // not touch the window after all.
        let from = clock.reading(zone, self.instants.start);
        let to = clock.reading(zone, self.instants.end);
        let window = from.plus(-(length + Span::days(1)))..to.plus(Span::days(1));
        for reading in self.starts(event, start.local, until, extra, window) {
            let begins = clock.instant_in(zone, reading);
            // An end reading the clocks skipped can land before the start;
            // then the length is all there is to go by.
            let on_the_clock = on_one_clock.then(|| clock.instant_in(zone, reading.plus(length)));
            let ends = on_the_clock
                .filter(|ends| *ends > begins)
                .unwrap_or(begins.plus(length));
            if !skipped.has(reading.date(), Some(begins)) {
                let time = OccurrenceTime::Timed {
                    start: begins,
                    end: ends,
                };
                self.add(event, time);
            }
        }
    }

    /// The starts of an event inside `window`, as readings of the event's
    /// own clock: its first, those of its rule and its extra ones.
    fn starts(
        &mut self,
        event: &Event,
        first: DateTime,
        until: Option<DateTime>,
        extra: impl Iterator<Item = DateTime>,
        window: Range<DateTime>,
    ) -> Vec<DateTime> {
        let mut starts = match &event.recurrence.rule {
            Some(rule) => expand_within(rule, first, until, window.clone(), &mut self.budget),
            None if window.contains(&first) => vec![first],
            None => Vec::new(),
        };
        let extra = extra.take(MAX_RECURRENCE_DATES);
        starts.extend(extra.filter(|start| window.contains(start)));
        starts.sort_unstable();
        starts.dedup();
        starts
    }
}

/// Occurrences named by their start, the way excluded dates and
/// replacements name them.
struct Named {
    days: Vec<Date>,
    instants: Vec<Timestamp>,
}

impl Named {
    /// With a clock a reading names an instant; without one, for events of
    /// whole days, it names its day.
    fn collect<'w>(named: impl Iterator<Item = &'w When>, clock: Option<&Clock>) -> Self {
        let (mut days, mut instants) = (Vec::new(), Vec::new());
        for when in named.take(2 * MAX_RECURRENCE_DATES) {
            match (when, clock) {
                (When::Day(day), _) => days.push(*day),
                (When::Time(reading), None) => days.push(reading.local.date()),
                (When::Time(reading), Some(clock)) => instants.push(clock.instant(reading)),
            }
        }
        days.sort_unstable();
        instants.sort_unstable();
        Self { days, instants }
    }

    fn has(&self, day: Date, instant: Option<Timestamp>) -> bool {
        self.days.binary_search(&day).is_ok()
            || instant.is_some_and(|instant| self.instants.binary_search(&instant).is_ok())
    }
}
