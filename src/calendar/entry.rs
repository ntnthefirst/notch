//! Reads an event typed on one line, in Dutch or English: `lunch met Sam
//! morgen 12u`, `next tuesday 3-4pm dentist`, `elke maandag 9u
//! teamoverleg`, `verjaardag Mila 3 juni`.
//!
//! [`read`] gives the event as a [`Draft`] for the store, and the parts of
//! the line it understood, so the line can be tinted and its reading shown
//! while it is typed. What is left of the line is the title.
//!
//! Nothing is guessed. A part that can be read in two ways, or that the
//! calendar cannot have, such as `31 februari`, `half` or the `9` in
//! `Plan 9`, stays in the title. Where a convention fills something in, it
//! is always the same one:
//!
//! - no time makes a whole day, no day makes today, and a time without a
//!   day is the next time the clock shows it;
//! - a date without a year is the next one, today included;
//! - a weekday is the first one after today, `deze` or `this` may be today,
//!   and `volgende` or `next` is the one in the week after this;
//! - `half 3` and `om 3` are on a 12-hour clock and fall in the day, from
//!   [`ENTRY_DAY_STARTS_HOUR`](super::limits::ENTRY_DAY_STARTS_HOUR) on,
//!   unless a word such as `vanavond` says otherwise;
//! - `2u` is a time of day, and a length once the line has another time;
//! - a start without an end lasts
//!   [`ENTRY_DEFAULT_MINUTES`](super::limits::ENTRY_DEFAULT_MINUTES).

mod build;
mod clock;
mod date;
mod found;
mod length;
mod place;
mod repeat;
mod tokens;
mod words;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_dates;
#[cfg(test)]
mod tests_lengths;
#[cfg(test)]
mod tests_not;
#[cfg(test)]
mod tests_parts;
#[cfg(test)]
mod tests_times;

use std::ops::Range;

use self::found::Candidate;
use self::tokens::Line;
use super::clock::Clock;
use super::date::{DateTime, Timestamp};
use super::event::{EventTime, ZoneRef};
use super::limits::MAX_ENTRY_BYTES;
use super::store::Draft;
use super::zone::Zones;

/// The order of the numbers in a date such as `3/4`, which depends on
/// where the user lives. Windows knows it as the short date order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateOrder {
    DayMonthYear,
    MonthDayYear,
    YearMonthDay,
}

/// What a line is read against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context {
    /// What the user's clock and calendar show now.
    pub now: DateTime,
    /// The zone the times of the event are in.
    pub zone: ZoneRef,
    pub order: DateOrder,
}

impl Context {
    /// For a user in the named zone, at an instant.
    pub fn at(now: Timestamp, zones: &dyn Zones, zone: &str, order: DateOrder) -> Self {
        Self {
            now: Clock::new(zones, zone).local(now),
            zone: ZoneRef::Named(zone.to_owned()),
            order,
        }
    }
}

/// What a part of the line says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    Date,
    Time,
    /// How long the event lasts.
    Length,
    Repeat,
    Place,
}

/// A part of the line that was understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub kind: PartKind,
    /// Where it stands in the text, in bytes. Both ends lie between
    /// characters.
    pub range: Range<usize>,
}

/// What a line was read as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The event to save. Its title is what was left of the line, and can
    /// be empty.
    pub draft: Draft,
    /// The parts that were understood, in the order they stand in the
    /// line. They never overlap.
    pub parts: Vec<Part>,
}

/// Reads a line. There is always a reading: a line in which nothing is
/// understood is a whole day today with the line as its title.
pub fn read(text: &str, context: &Context) -> Reading {
    if text.len() > MAX_ENTRY_BYTES {
        let today = context.now.date();
        let whole_day = EventTime::AllDay {
            start: today,
            end: today.add_days(1),
        };
        return Reading {
            draft: Draft::new(text.trim(), whole_day),
            parts: Vec::new(),
        };
    }
    let line = Line::scan(text);
    build::reading(text, &line, &scan(&line, context), context)
}

/// Everything on the line that could be a day, a time, a length or a
/// repeat, from left to right. Finds never overlap.
fn scan(line: &Line, context: &Context) -> Vec<Candidate> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < line.len() {
        let hit = line
            .starts_fresh(at)
            .then(|| {
                repeat::at(line, at)
                    .or_else(|| date::at(line, at, context))
                    .or_else(|| clock::at(line, at))
                    .or_else(|| length::at(line, at))
            })
            .flatten()
            .filter(|(_, next)| *next > at && line.ends_clean(*next));
        match hit {
            Some((what, next)) => {
                found.push(Candidate {
                    found: what,
                    tokens: at..next,
                });
                at = next;
            }
            None => at += 1,
        }
    }
    found
}
