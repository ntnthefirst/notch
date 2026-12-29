//! Dates and times as people write them, in Dutch and English:
//! `29/12/2026`, `29 december`, `Dec 29th, 2026`, `morgen 14u30`,
//! `Friday at 2pm`, `14:00-15:30`, `2026-12-29T14:30:00Z`.
//!
//! The text must be a date or a time and nothing else. What the text
//! leaves open, such as the year of `29 december` or which Friday is
//! meant, stays open here: the calendar settles it against today.

mod date;
mod time;
mod tokens;
mod words;

#[cfg(test)]
mod tests;

use crate::theme::clipboard::DATE_MAX_LENGTH;
use tokens::Cursor;
pub use words::Weekday;

/// A moment or a day somebody wrote down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct When {
    pub day: Option<Day>,
    pub time: Option<Clock>,
    /// The end of a span such as `14:00-15:30`, on the same day.
    pub until: Option<Clock>,
    /// Minutes east of UTC, for a timestamp that names its zone. Without
    /// one the time is local.
    pub utc_offset: Option<i16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Day {
    /// Days from today: 0 is today, 1 is tomorrow.
    FromToday(u8),
    /// The coming day with this name.
    Weekday(Weekday),
    /// A calendar date. Written dates often leave the year out.
    Date {
        year: Option<u16>,
        month: u8,
        day: u8,
    },
}

/// A time of day on the 24-hour clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub hour: u8,
    pub minute: u8,
}

/// Reads a text that is one date, one time, or both.
pub fn parse(text: &str) -> Option<When> {
    let text = text.trim();
    if text.is_empty() || text.len() > DATE_MAX_LENGTH {
        return None;
    }
    let pieces = tokens::scan(text)?;
    let mut cursor = Cursor::new(&pieces);
    cursor
        .attempt(day_first)
        .or_else(|| cursor.attempt(time_first))
}

/// A day, then maybe a time: `vrijdag 29 december om 14u30`. Also a time
/// with no day at all.
fn day_first(cursor: &mut Cursor) -> Option<When> {
    let day = cursor.attempt(date::day);
    let year_first = matches!(day, Some((_, true)));
    let mut when = When {
        day: day.map(|(day, _)| day),
        ..When::default()
    };
    if cursor.done() {
        // "vrijdag" or "morgen" alone is a word, not an appointment.
        let dated = matches!(when.day, Some(Day::Date { .. }));
        return dated.then_some(when);
    }
    if year_first && cursor.joined_word_in(&["t"]) {
        when.time = Some(time::time(cursor)?.0);
        when.utc_offset = cursor.attempt(|cursor| time::zone(cursor, true));
    } else {
        if when.day.is_some() {
            cursor.mark(',');
        }
        let announced = cursor.word_in(words::AT);
        let span = time::span(cursor)?;
        if span.vague && when.day.is_none() && !announced {
            return None;
        }
        when.time = Some(span.start);
        when.until = span.end;
        if year_first && span.end.is_none() {
            // After a space, a minus is the dash of a span, not a zone.
            when.utc_offset = cursor.attempt(|cursor| time::zone(cursor, false));
        }
    }
    cursor.done().then_some(when)
}

/// A time, then a day: `2pm tomorrow`, `14:30 on Friday`.
fn time_first(cursor: &mut Cursor) -> Option<When> {
    let span = time::span(cursor)?;
    cursor.mark(',');
    cursor.word_in(words::ON);
    let (day, _) = date::day(cursor)?;
    cursor.done().then_some(When {
        day: Some(day),
        time: Some(span.start),
        until: span.end,
        utc_offset: None,
    })
}
