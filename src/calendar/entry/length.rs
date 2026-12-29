//! How long something lasts, or how long from now it starts: `30 min`,
//! `2 hours`, `for an hour`, `een kwartier`, `anderhalf uur`, `2 dagen`,
//! `over 2 uur`, `in 3 days`.
//!
//! `2u` and `2 uur` on their own are for the clock to read: they are a
//! time of day as often as a length. After a word that announces a length
//! they can only be one.

use super::found::{Amount, Found};
use super::tokens::Line;
use super::words;
use crate::calendar::limits::MAX_ENTRY_DAYS;

const MINUTES_PER_HOUR: u32 = 60;
const MINUTES_PER_DAY: u32 = 24 * MINUTES_PER_HOUR;
const DAYS_PER_WEEK: u32 = 7;
/// More digits than a count of minutes, hours or days has.
const MAX_COUNT_DIGITS: usize = 3;
const QUARTER: u32 = 15;
const HALF_HOUR: u32 = 30;
const HOUR_AND_A_HALF: u32 = 90;

/// A length at a position, with the word that announces it.
pub(super) fn at(line: &Line, at: usize) -> Option<(Found, usize)> {
    let lasting = line.is_word(at, words::FOR);
    let from_now = line.is_word(at, words::IN);
    let announced = lasting || from_now;
    let start = at + usize::from(announced);
    if announced && line.glued(start) {
        return None;
    }
    let (amount, next) = named(line, start).or_else(|| counted(line, start, announced))?;
    let found = if from_now {
        Found::Offset(amount)
    } else {
        Found::Length(amount)
    };
    Some((found, next))
}

/// Lengths that have a name: `een kwartier`, `half uur`, `half an hour`,
/// `anderhalf uur`, `een uurtje`.
fn named(line: &Line, at: usize) -> Option<(Amount, usize)> {
    let at = at + usize::from(line.is_word(at, words::ONE));
    let hour = |at: usize| line.is_word(at, &["uur", "uurtje", "hour"]);
    let (minutes, next) = match line.word(at)? {
        "kwartier" | "kwartiertje" => (QUARTER, at + 1),
        "halfuur" | "halfuurtje" => (HALF_HOUR, at + 1),
        "uurtje" => (MINUTES_PER_HOUR, at + 1),
        "half" if hour(at + 1) => (HALF_HOUR, at + 2),
        "half" if line.is_word(at + 1, &["an"]) && hour(at + 2) => (HALF_HOUR, at + 3),
        "anderhalf" if hour(at + 1) => (HOUR_AND_A_HALF, at + 2),
        _ => return None,
    };
    Some((Amount::Minutes(minutes), next))
}

/// A number and a unit: `30 min`, `2 hours`, `3 dagen`. After a word that
/// announces a length also `an hour`, `2u` and `1u30`.
fn counted(line: &Line, at: usize, announced: bool) -> Option<(Amount, usize)> {
    let article = announced && line.is_word(at, words::ONE);
    let count = if article {
        1
    } else {
        line.number(at)
            .filter(|count| *count > 0 && line.digits(at) <= MAX_COUNT_DIGITS)?
    };
    let unit = line.word(at + 1)?;
    let mut next = at + 2;
    let amount = if words::MINUTES.contains(&unit) {
        Amount::Minutes(count)
    } else if words::HOURS.contains(&unit) {
        Amount::Minutes(count * MINUTES_PER_HOUR)
    } else if announced && words::HOUR_MARKS.contains(&unit) {
        let mut minutes = count * MINUTES_PER_HOUR;
        if line.glued(next) && line.digits(next) == 2 {
            minutes += line
                .number(next)
                .filter(|extra| *extra < MINUTES_PER_HOUR)?;
            next += 1;
        }
        Amount::Minutes(minutes)
    } else if words::DAY_UNITS.contains(&unit) {
        Amount::Days(count)
    } else if words::WEEK_UNITS.contains(&unit) {
        Amount::Days(count * DAYS_PER_WEEK)
    } else {
        return None;
    };
    within_bounds(amount).then_some((amount, next))
}

/// Whether a length is one an event can have.
pub(super) fn within_bounds(amount: Amount) -> bool {
    match amount {
        Amount::Minutes(minutes) => (1..=MAX_ENTRY_DAYS * MINUTES_PER_DAY).contains(&minutes),
        Amount::Days(days) => (1..=MAX_ENTRY_DAYS).contains(&days),
    }
}
