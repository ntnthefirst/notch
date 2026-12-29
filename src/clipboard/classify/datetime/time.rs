//! The time part: `14:30`, `14u30`, `2:30 pm`, `14.30 uur`, `9u`, spans
//! such as `14:00-15:30`, and the zone at the end of a timestamp.

use super::Clock;
use super::tokens::Cursor;
use super::words::{AFTERNOON, FROM, HOUR_LETTER, HOUR_WORD, MORNING, UNTIL};

const LAST_HOUR: u32 = 23;
const LAST_MINUTE: u32 = 59;
const HALF_DAY: u32 = 12;
const MINUTES_IN_HOUR: u32 = 60;
/// No place on earth is further from UTC than this many hours.
const LARGEST_OFFSET: u32 = 14;
/// Hyphen, en dash and em dash: all three are written between two times.
const SPAN_MARKS: [char; 3] = ['-', '\u{2013}', '\u{2014}'];

/// One or two times of day.
pub(super) struct Span {
    pub start: Clock,
    pub end: Option<Clock>,
    /// A lone hour with nothing but the hour word, as in `9 uur`. On its
    /// own that is as likely a length of time as a time of day.
    pub vague: bool,
}

/// How the minutes were written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// `14:30`, clear by itself.
    Colon,
    /// `14u30`, clear by itself.
    Letter,
    /// `14.30`, a time only with a word after it.
    Point,
    /// `14`, a time only with a word after it.
    Hour,
}

/// What stands after the digits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Suffix {
    None,
    Morning,
    Afternoon,
    HourWord,
}

pub(super) fn span(cursor: &mut Cursor) -> Option<Span> {
    let opened = cursor.word_in(FROM);
    let (start, start_vague) = time(cursor)?;
    let joined = SPAN_MARKS.iter().any(|&mark| cursor.mark(mark)) || cursor.word_in(UNTIL);
    let end = if joined { Some(time(cursor)?.0) } else { None };
    if opened && end.is_none() {
        return None;
    }
    Some(Span {
        start,
        end,
        // Two hours with a dash between them are times of day.
        vague: start_vague && end.is_none(),
    })
}

/// One time of day, and whether it is vague.
pub(super) fn time(cursor: &mut Cursor) -> Option<(Clock, bool)> {
    let (hour, digits) = cursor.number()?;
    if digits > 2 {
        return None;
    }
    let mut minute = 0;
    let shape = if cursor.joined_mark(':') {
        minute = cursor.two_digits()?;
        seconds(cursor)?;
        Shape::Colon
    } else if cursor.joined_word_in(&[HOUR_LETTER]) {
        match cursor.two_digits() {
            Some(minutes) => {
                minute = minutes;
                Shape::Letter
            }
            None => return clock(hour, 0, Suffix::None).map(|clock| (clock, true)),
        }
    } else if let Some(minutes) = cursor.attempt(|cursor| {
        cursor
            .joined_mark('.')
            .then(|| cursor.two_digits())
            .flatten()
    }) {
        minute = minutes;
        Shape::Point
    } else {
        Shape::Hour
    };
    let suffix = suffix(cursor, shape);
    let stands_alone = matches!(shape, Shape::Colon | Shape::Letter);
    if suffix == Suffix::None && !stands_alone {
        return None;
    }
    let vague = shape == Shape::Hour && suffix == Suffix::HourWord;
    clock(hour, minute, suffix).map(|clock| (clock, vague))
}

/// Seconds, and fractions of them, are checked and then dropped: a
/// calendar plans in minutes.
fn seconds(cursor: &mut Cursor) -> Option<()> {
    if !cursor.joined_mark(':') {
        return Some(());
    }
    let seconds = cursor.two_digits()?;
    if cursor.joined_mark('.') {
        cursor.joined_number()?;
    }
    (seconds <= LAST_MINUTE).then_some(())
}

fn suffix(cursor: &mut Cursor, shape: Shape) -> Suffix {
    if shape == Shape::Letter {
        Suffix::None
    } else if cursor.word_in(&[MORNING]) {
        Suffix::Morning
    } else if cursor.word_in(&[AFTERNOON]) {
        Suffix::Afternoon
    } else if cursor.word_in(&[HOUR_WORD, HOUR_LETTER]) {
        Suffix::HourWord
    } else {
        Suffix::None
    }
}

fn clock(hour: u32, minute: u32, suffix: Suffix) -> Option<Clock> {
    let hour = match suffix {
        Suffix::None | Suffix::HourWord => hour,
        // Twelve in the morning is midnight, twelve in the afternoon noon.
        Suffix::Morning if (1..=HALF_DAY).contains(&hour) => hour % HALF_DAY,
        Suffix::Afternoon if (1..=HALF_DAY).contains(&hour) => hour % HALF_DAY + HALF_DAY,
        Suffix::Morning | Suffix::Afternoon => return None,
    };
    if hour > LAST_HOUR || minute > LAST_MINUTE {
        return None;
    }
    Some(Clock {
        hour: u8::try_from(hour).ok()?,
        minute: u8::try_from(minute).ok()?,
    })
}

/// The zone at the end of a timestamp, in minutes east of UTC: `Z`,
/// `+01:00`, `-0500`. A minus counts only where it cannot be the dash of
/// a span.
pub(super) fn zone(cursor: &mut Cursor, minus_allowed: bool) -> Option<i16> {
    if cursor.word_in(&["z"]) {
        return Some(0);
    }
    let sign = if cursor.mark('+') {
        1
    } else if minus_allowed && (cursor.mark('-') || cursor.mark('\u{2212}')) {
        -1
    } else {
        return None;
    };
    let (first, digits) = cursor.joined_number()?;
    let (hours, minutes) = match digits {
        4 => (first / 100, first % 100),
        2 if cursor.joined_mark(':') => (first, cursor.two_digits()?),
        2 => (first, 0),
        _ => return None,
    };
    if hours > LARGEST_OFFSET || minutes > LAST_MINUTE {
        return None;
    }
    let offset = i16::try_from(hours * MINUTES_IN_HOUR + minutes).ok()?;
    Some(sign * offset)
}
