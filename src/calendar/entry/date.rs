//! Days as people type them: `morgen`, `next tuesday`, `vrijdagavond`,
//! `14 maart`, `June 3rd, 2027`, `14/3` and `2026-03-14`.
//!
//! A day without a year is the next one the calendar has, today included.
//! A day the calendar does not have, such as 31 February, is not a day.

use super::found::{DayPart, Found};
use super::tokens::Line;
use super::{Context, DateOrder, clock, words};
use crate::calendar::date::Date;

/// Years to look ahead for a day without a year. 29 February can be this
/// far away: 2096 to 2104.
const YEARS_AHEAD: i32 = 8;
/// A number after a month counts as a year only within these.
const YEARS: std::ops::RangeInclusive<u32> = 1900..=2199;
/// What a year written with two digits is counted from.
const CENTURY: u32 = 2000;
/// Marks between the numbers of a date. A dash and a dot only make a date
/// with a year, because `3-4` and `14.3` are so many other things.
const SLASH: char = '/';
const SEPARATORS: [char; 3] = [SLASH, '-', '.'];
/// `24/7` is around the clock, not 24 July.
const AROUND_THE_CLOCK: (u32, u32) = (24, 7);

/// A day and where the tokens after it start.
struct Dated {
    day: Date,
    part: Option<DayPart>,
    next: usize,
}

/// A day at a position, with the word that announces it, if any.
pub(super) fn at(line: &Line, at: usize, context: &Context) -> Option<(Found, usize)> {
    let mut start = at;
    if line.is_word(start, words::ON) && !line.glued(start + 1) {
        start += 1;
    }
    // "on the 3rd of June"
    if line.is_word(start, &["the"]) && line.number(start + 1).is_some() {
        start += 1;
    }
    let today = context.now.date();
    let dated = relative(line, start, today)
        .or_else(|| weekday(line, start, today, context.order))
        .or_else(|| exact(line, start, today, context.order))?;
    let found = Found::Day {
        day: dated.day,
        part: dated.part,
    };
    Some((found, dated.next))
}

/// `morgen`, `tomorrow evening`, `this afternoon`.
fn relative(line: &Line, at: usize, today: Date) -> Option<Dated> {
    let word = line.word(at)?;
    let after = line.word(at + 1).and_then(words::part);
    if let Some((ahead, part)) = words::day(word) {
        let spoken = part.is_none() && after.is_some();
        return Some(Dated {
            day: today.add_days(ahead),
            part: part.or(after),
            next: at + 1 + usize::from(spoken),
        });
    }
    // "this" with a weekday is for `weekday`.
    (words::THIS.contains(&word) && after.is_some()).then_some(Dated {
        day: today,
        part: after,
        next: at + 2,
    })
}

/// Which of the days with a name is meant.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Which {
    /// The first one after today.
    Coming,
    /// The first one from today on.
    This,
    /// The one in the week after this one.
    Next,
}

/// `vrijdag`, `next tuesday`, `volgende week dinsdag`, `friday evening`,
/// and a weekday in front of a date, which then says which day it is.
fn weekday(line: &Line, at: usize, today: Date, order: DateOrder) -> Option<Dated> {
    let word = line.word(at)?;
    let (which, mut next) = if words::NEXT.contains(&word) {
        (
            Which::Next,
            at + 1 + usize::from(line.is_word(at + 1, words::WEEK)),
        )
    } else if words::THIS.contains(&word) {
        (Which::This, at + 1)
    } else if words::COMING.contains(&word) {
        (Which::Coming, at + 1)
    } else {
        (Which::Coming, at)
    };
    let (name, mut part) = words::weekday_and_part(line.word(next)?)?;
    next += 1;
    if part.is_none()
        && let Some(spoken) = line.word(next).and_then(words::part)
    {
        part = Some(spoken);
        next += 1;
    }
    let after = next + usize::from(line.is_mark(next, &[',']));
    if let Some(dated) = exact(line, after, today, order) {
        return Some(Dated { part, ..dated });
    }
    let ahead = i64::from(name.days_since(today.weekday()));
    let day = match which {
        Which::Coming if ahead == 0 => today.add_days(7),
        Which::Coming | Which::This => today.add_days(ahead),
        Which::Next => today
            .week_start()
            .add_days(7 + i64::from(name.days_from_monday())),
    };
    Some(Dated { day, part, next })
}

/// A day of a month, with the month as a name or as a number.
fn exact(line: &Line, at: usize, today: Date, order: DateOrder) -> Option<Dated> {
    let (written, next) = day_first(line, at)
        .or_else(|| month_first(line, at))
        .or_else(|| numeric(line, at, order))?;
    let day = written.resolve(today)?;
    Some(Dated {
        day,
        part: None,
        next,
    })
}

/// A date as written, before it is known whether the calendar has it.
struct Written {
    day: u32,
    month: u32,
    year: Option<u32>,
}

impl Written {
    fn resolve(&self, today: Date) -> Option<Date> {
        let day = u8::try_from(self.day).ok()?;
        let month = u8::try_from(self.month).ok()?;
        match self.year {
            Some(year) => Date::new(i32::try_from(year).ok()?, month, day),
            None => (today.year()..=today.year().saturating_add(YEARS_AHEAD))
                .filter_map(|year| Date::new(year, month, day))
                .find(|date| *date >= today),
        }
    }
}

/// `14 maart`, `3rd of June 2027`.
fn day_first(line: &Line, at: usize) -> Option<(Written, usize)> {
    let day = line.number(at)?;
    let mut next = at + 1;
    if line.glued(next) && line.is_word(next, words::ORDINALS) {
        next += 1;
    }
    if line.is_word(next, &["of"]) {
        next += 1;
    }
    let month = u32::from(words::month(line.word(next)?)?);
    let (year, next) = year_after(line, next + 1);
    Some((Written { day, month, year }, next))
}

/// `March 14`, `June 3rd, 2027`. Not `Jan 12u`, where Jan is somebody to
/// meet at noon, and not `Jan 3 maart`.
fn month_first(line: &Line, at: usize) -> Option<(Written, usize)> {
    let month = u32::from(words::month(line.word(at)?)?);
    let day = line.number(at + 1)?;
    let mut next = at + 2;
    if line.glued(next) && line.is_word(next, words::ORDINALS) {
        next += 1;
    } else if clock::is_marked(line, at + 1) || line.word(next).and_then(words::month).is_some() {
        return None;
    }
    let comma = usize::from(line.is_mark(next, &[',']));
    let (year, next) = match year_after(line, next + comma) {
        (Some(year), after) => (Some(year), after),
        (None, _) => (None, next),
    };
    Some((Written { day, month, year }, next))
}

/// A year at a position, if there is one, and where the tokens after it
/// start.
fn year_after(line: &Line, at: usize) -> (Option<u32>, usize) {
    match line.number(at) {
        Some(year) if line.digits(at) == 4 && YEARS.contains(&year) => (Some(year), at + 1),
        _ => (None, at),
    }
}

/// `14/3`, `14/03/2026`, `14-3-2026`, `14.3.26` and `2026-03-14`, in the
/// order of the user's region unless the year stands first.
fn numeric(line: &Line, at: usize, order: DateOrder) -> Option<(Written, usize)> {
    let first = line.number(at)?;
    let mark = *SEPARATORS
        .iter()
        .find(|mark| line.is_mark(at + 1, &[**mark]))?;
    let joined = |at: usize| line.glued(at).then(|| line.number(at)).flatten();
    let second = joined(at + 2).filter(|_| line.glued(at + 1))?;
    let third = (line.glued(at + 3) && line.is_mark(at + 3, &[mark]))
        .then(|| joined(at + 4))
        .flatten();
    let next = if third.is_some() { at + 5 } else { at + 3 };
    // "1/2/3/4" and "1/2-3" are something else.
    if line.glued(next) && line.is_mark(next, &SEPARATORS) {
        return None;
    }
    let year_first = line.digits(at) == 4;
    let (day, month, year) = match (third, year_first, order) {
        (Some(third), true, _) => (third, second, Some((first, 4))),
        (None, true, _) => return None,
        (None, false, _) if mark != SLASH => return None,
        (None, false, DateOrder::DayMonthYear) => (first, second, None),
        (None, false, _) => (second, first, None),
        (Some(third), false, DateOrder::DayMonthYear) => {
            (first, second, Some((third, line.digits(at + 4))))
        }
        (Some(third), false, DateOrder::MonthDayYear) => {
            (second, first, Some((third, line.digits(at + 4))))
        }
        (Some(third), false, DateOrder::YearMonthDay) => {
            (third, second, Some((first, line.digits(at))))
        }
    };
    if year.is_none() && (day, month) == AROUND_THE_CLOCK {
        return None;
    }
    let year = match year {
        Some((year, 4)) => Some(year),
        Some((year, 2)) => Some(CENTURY + year),
        Some(_) => return None,
        None => None,
    };
    Some((Written { day, month, year }, next))
}
