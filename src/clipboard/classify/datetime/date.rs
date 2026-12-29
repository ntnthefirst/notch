//! The day part: `29/12/2026`, `2026-12-29`, `29 december`, `Dec 29th`,
//! `vrijdag`, `tomorrow`.

use std::ops::RangeInclusive;

use super::Day;
use super::tokens::Cursor;
use super::words::{self, ORDINALS};

/// Years a date may name. Anything else is more likely another number.
const YEARS: RangeInclusive<u32> = 1900..=2199;
/// What a two-digit year is counted from.
const CENTURY: u32 = 2000;
const MONTHS_IN_YEAR: u32 = 12;
const DATE_SEPARATORS: [char; 3] = ['/', '-', '.'];

/// A day, and whether it was written year first as timestamps are.
pub(super) fn day(cursor: &mut Cursor) -> Option<(Day, bool)> {
    let weekday = cursor.attempt(weekday);
    if weekday.is_some() {
        cursor.mark(',');
    }
    if let Some(date) = cursor.attempt(numeric) {
        return Some(date);
    }
    if let Some(date) = cursor.attempt(day_then_month) {
        return Some((date, false));
    }
    if let Some(date) = cursor.attempt(month_then_day) {
        return Some((date, false));
    }
    // A date says more than the day name in front of it; without a date
    // the name is all there is.
    let named = match weekday {
        Some(weekday) => Day::Weekday(weekday),
        None => Day::FromToday(words::relative_day(cursor.word()?)?),
    };
    Some((named, false))
}

fn weekday(cursor: &mut Cursor) -> Option<words::Weekday> {
    let weekday = words::weekday(cursor.word()?)?;
    // Short forms are often written with a full stop.
    cursor.joined_mark('.');
    Some(weekday)
}

fn month(cursor: &mut Cursor) -> Option<u32> {
    let month = words::month(cursor.word()?)?;
    cursor.joined_mark('.');
    Some(month)
}

/// Three numbers with the same separator and no spaces: `29/12/2026`,
/// `29-12-2026`, `29.12.2026` or year first.
fn numeric(cursor: &mut Cursor) -> Option<(Day, bool)> {
    let (first, first_digits) = cursor.number()?;
    let separator = cursor.joined_mark_in(&DATE_SEPARATORS)?;
    let (second, second_digits) = cursor.joined_number()?;
    if !cursor.joined_mark(separator) {
        return None;
    }
    let (third, third_digits) = cursor.joined_number()?;
    if second_digits > 2 {
        return None;
    }
    if first_digits == 4 {
        if third_digits > 2 {
            return None;
        }
        return Some((date(Some(first), second, third)?, true));
    }
    let year = match third_digits {
        4 => third,
        // "29-12-26" could be many things; with slashes it is a date.
        2 if separator == '/' => CENTURY + third,
        _ => return None,
    };
    if first_digits > 2 {
        return None;
    }
    // The day comes first, as in Dutch. The month comes first only when
    // the numbers allow no other reading, as in 12/29/2026.
    let (day, month) = if second > MONTHS_IN_YEAR && first <= MONTHS_IN_YEAR {
        (second, first)
    } else {
        (first, second)
    };
    Some((date(Some(year), month, day)?, false))
}

/// `29 december 2026`, `29 dec.`, `29th of December`, `1e mei`.
fn day_then_month(cursor: &mut Cursor) -> Option<Day> {
    let day = day_number(cursor)?;
    cursor.word_in(&["of"]);
    let month = month(cursor)?;
    let year = cursor.attempt(year);
    date(year, month, day)
}

/// `December 29, 2026`, `Dec 29th`.
fn month_then_day(cursor: &mut Cursor) -> Option<Day> {
    let month = month(cursor)?;
    let day = day_number(cursor)?;
    let year = cursor.attempt(year);
    date(year, month, day)
}

fn day_number(cursor: &mut Cursor) -> Option<u32> {
    let (day, digits) = cursor.number()?;
    cursor.joined_word_in(ORDINALS);
    (digits <= 2).then_some(day)
}

fn year(cursor: &mut Cursor) -> Option<u32> {
    cursor.mark(',');
    let (year, digits) = cursor.number()?;
    (digits == 4).then_some(year)
}

/// A date that exists. Without a year, 29 February is given the benefit
/// of the doubt.
fn date(year: Option<u32>, month: u32, day: u32) -> Option<Day> {
    if year.is_some_and(|year| !YEARS.contains(&year)) {
        return None;
    }
    let length = match month {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_none_or(is_leap) => 29,
        2 => 28,
        1..=MONTHS_IN_YEAR => 31,
        _ => return None,
    };
    if day == 0 || day > length {
        return None;
    }
    Some(Day::Date {
        year: year.and_then(|year| u16::try_from(year).ok()),
        month: u8::try_from(month).ok()?,
        day: u8::try_from(day).ok()?,
    })
}

fn is_leap(year: u32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}
