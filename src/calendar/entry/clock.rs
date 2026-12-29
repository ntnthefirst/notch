//! Times of day as people type them: `12u`, `12u30`, `12:30`, `3pm`,
//! `half 3`, `kwart voor 3`, `om 3`, and spans such as `9:30-10:30`,
//! `3-4pm` and `van 14u tot 15u30`.
//!
//! A number on its own is never a time. It needs a mark (`u`, `:`, `pm`),
//! a word in front that announces a time, or the other side of a span.

use super::found::{ClockTime, DayPart, Found, Half};
use super::tokens::{Kind, Line};
use super::words;
use crate::calendar::date::Time;
use crate::calendar::limits::ENTRY_DAY_STARTS_HOUR;

const MINUTES_PER_HOUR: u32 = 60;
const HALF_DAY_HOURS: u32 = 12;
const HALF_DAY_MINUTES: u32 = HALF_DAY_HOURS * MINUTES_PER_HOUR;
const LAST_HOUR: u32 = 23;
const LAST_MINUTE: u32 = 59;

/// What says that a number is a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    /// Nothing: a number and no more.
    None,
    /// `u`, `h` or `uur`: a time on the 24-hour clock, or so many hours.
    Hours,
    /// `12:30`, on the 24-hour clock.
    Colon,
    Am,
    Pm,
    /// `half 3`, `kwart over 3`: on a 12-hour clock.
    Phrase,
    /// `noon`.
    Exact,
}

/// One side of a time: a reading, what marks it and where the tokens
/// after it start.
#[derive(Clone, Copy, Debug)]
struct Piece {
    hour: u32,
    minute: u32,
    mark: Mark,
    next: usize,
}

impl ClockTime {
    /// The time that is meant, given the part of the day the line names.
    pub(super) fn settle(self, part: Option<DayPart>) -> Option<Time> {
        let late = matches!(part, Some(DayPart::Afternoon | DayPart::Evening));
        let twelve = HALF_DAY_HOURS as u8;
        let hour = match self.half {
            Half::AsWritten if late && (1..twelve).contains(&self.hour) => self.hour + twelve,
            Half::Fixed | Half::AsWritten => self.hour,
            Half::Open => {
                let hour = self.hour % twelve;
                let after_noon = match part {
                    // Twelve o'clock in the morning is still noon.
                    _ if hour == 0 => true,
                    Some(DayPart::Morning) => false,
                    Some(DayPart::Afternoon | DayPart::Evening) => true,
                    None => hour < ENTRY_DAY_STARTS_HOUR,
                };
                hour + if after_noon { twelve } else { 0 }
            }
        };
        Time::new(hour, self.minute, 0)
    }

    /// The times an end written like this can stand for, earliest first.
    pub(super) fn readings(self) -> impl Iterator<Item = Time> {
        let twelve = HALF_DAY_HOURS as u8;
        let hour = match self.half {
            Half::Open => self.hour % twelve,
            Half::Fixed | Half::AsWritten => self.hour,
        };
        let later = (self.half != Half::Fixed && hour < twelve).then_some(hour + twelve);
        [Some(hour), later]
            .into_iter()
            .flatten()
            .filter_map(move |hour| Time::new(hour, self.minute, 0))
    }
}

/// A time or a span at a position, with the word that announces it.
pub(super) fn at(line: &Line, at: usize) -> Option<(Found, usize)> {
    let announced = line.is_word(at, words::AT);
    let opened = line.is_word(at, words::FROM);
    let start = at + usize::from(announced || opened);
    if start > at && line.glued(start) {
        return None;
    }
    let first = piece(line, start)?;
    if let Some(found) = span(line, &first) {
        return Some(found);
    }
    // "van 9u" without an end: "van" is not part of the time.
    if opened {
        return None;
    }
    let found = match first.mark {
        Mark::None if announced => Found::Clock {
            start: bare_hour(line, &first)?,
            end: None,
        },
        Mark::None => return None,
        Mark::Hours if !announced => Found::Hours {
            hours: first.hour,
            minutes: first.minute,
        },
        _ => Found::Clock {
            start: reading(&first)?,
            end: None,
        },
    };
    Some((found, first.next))
}

/// Whether the number at a position carries a mark of time, as the `12`
/// in `12u` and in `12:30` does.
pub(super) fn is_marked(line: &Line, at: usize) -> bool {
    digits(line, at).is_some_and(|piece| piece.mark != Mark::None)
}

/// The rest of a span that starts with `first`: a dash or a word, and a
/// second time. At least one of the two has to carry a mark.
fn span(line: &Line, first: &Piece) -> Option<(Found, usize)> {
    let dash = line.is_mark(first.next, words::DASHES);
    if !dash && !line.is_word(first.next, words::UNTIL) {
        return None;
    }
    let second = piece(line, first.next + 1)?;
    // "3pm - 5 people": a bare number after a loose dash is not an end.
    let tight = line.glued(first.next) && line.glued(first.next + 1);
    if second.mark == Mark::None && dash && !tight {
        return None;
    }
    let (start, end) = match (first.mark, second.mark) {
        (Mark::None, Mark::None) => return None,
        (Mark::None, Mark::Am | Mark::Pm) => {
            let end = reading(&second)?;
            (borrow_half(first, end, true)?, end)
        }
        (Mark::Am | Mark::Pm, Mark::None) => {
            let start = reading(first)?;
            (start, borrow_half(&second, start, false)?)
        }
        _ => (reading(first)?, reading(&second)?),
    };
    let found = Found::Clock {
        start,
        end: Some(end),
    };
    Some((found, second.next))
}

fn piece(line: &Line, at: usize) -> Option<Piece> {
    phrase(line, at).or_else(|| digits(line, at))
}

/// `half 3`, `half past 3`, `kwart over 3`, `quarter to 3`, `noon`.
fn phrase(line: &Line, at: usize) -> Option<Piece> {
    let word = line.word(at)?;
    if word == "noon" {
        return Some(Piece {
            hour: HALF_DAY_HOURS,
            minute: 0,
            mark: Mark::Exact,
            next: at + 1,
        });
    }
    // Minutes to add to the hour that is named, and where that hour stands.
    let (shift, hour_at) = match (word, line.word(at + 1)) {
        ("half", Some("past")) => (30, at + 2),
        ("half", _) => (HALF_DAY_MINUTES - 30, at + 1),
        ("kwart" | "quarter", Some("over" | "na" | "past" | "after")) => (15, at + 2),
        ("kwart" | "quarter", Some("voor" | "to" | "before")) => (HALF_DAY_MINUTES - 15, at + 2),
        _ => return None,
    };
    let hour = line
        .number(hour_at)
        .or_else(|| line.word(hour_at).and_then(words::number))
        .filter(|hour| (1..=HALF_DAY_HOURS).contains(hour))?;
    let minutes = (hour * MINUTES_PER_HOUR + shift) % HALF_DAY_MINUTES;
    Some(Piece {
        hour: match minutes / MINUTES_PER_HOUR {
            0 => HALF_DAY_HOURS,
            hour => hour,
        },
        minute: minutes % MINUTES_PER_HOUR,
        mark: Mark::Phrase,
        next: hour_at + 1,
    })
}

/// A number with whatever marks it as a time: `12u30`, `12:30`, `3 pm`,
/// `14.30 uur`, or nothing.
fn digits(line: &Line, at: usize) -> Option<Piece> {
    let hour = line.number(at).filter(|_| line.digits(at) <= 2)?;
    let mut piece = Piece {
        hour,
        minute: 0,
        mark: Mark::None,
        next: at + 1,
    };
    let split = line.glued(at + 1) && line.glued(at + 2) && line.digits(at + 2) == 2;
    let colon = split && line.is_mark(at + 1, &[':']);
    let dot = split && line.is_mark(at + 1, &['.']);
    if colon || dot {
        piece.minute = line.number(at + 2)?;
        piece.next = at + 3;
    }
    if colon {
        piece.mark = Mark::Colon;
    }
    let unit = piece.next;
    if line.is_word(unit, &[words::MORNING]) {
        piece.mark = Mark::Am;
        piece.next += 1;
    } else if line.is_word(unit, &[words::AFTERNOON]) {
        piece.mark = Mark::Pm;
        piece.next += 1;
    } else if line.is_word(unit, words::HOUR_MARKS) {
        piece.next += 1;
        if colon || dot {
            piece.mark = Mark::Colon;
        } else {
            piece.mark = Mark::Hours;
            if line.glued(piece.next) && line.digits(piece.next) == 2 {
                piece.minute = line.number(piece.next)?;
                piece.next += 1;
            }
        }
    } else if dot {
        // "12.30" alone is a number.
        return None;
    }
    (piece.minute <= LAST_MINUTE).then_some(piece)
}

/// What a piece says on the clock. A piece without a mark is read as on
/// the 24-hour clock, like the side of the span that has one.
fn reading(piece: &Piece) -> Option<ClockTime> {
    let (hour, half) = match piece.mark {
        Mark::Am | Mark::Pm if !(1..=HALF_DAY_HOURS).contains(&piece.hour) => return None,
        Mark::Am => (piece.hour % HALF_DAY_HOURS, Half::Fixed),
        Mark::Pm => (piece.hour % HALF_DAY_HOURS + HALF_DAY_HOURS, Half::Fixed),
        Mark::Phrase => (piece.hour, Half::Open),
        Mark::Exact => (piece.hour, Half::Fixed),
        Mark::None | Mark::Hours | Mark::Colon if piece.hour > LAST_HOUR => return None,
        Mark::None | Mark::Hours | Mark::Colon => (piece.hour, written_half(piece.hour)),
    };
    clock_time(hour, piece.minute, half)
}

/// Which half of the day an hour on the 24-hour clock is in, if the hour
/// itself tells.
pub(super) fn written_half(hour: u32) -> Half {
    if (1..=HALF_DAY_HOURS).contains(&hour) {
        Half::AsWritten
    } else {
        Half::Fixed
    }
}

pub(super) fn clock_time(hour: u32, minute: u32, half: Half) -> Option<ClockTime> {
    Some(ClockTime {
        hour: u8::try_from(hour)
            .ok()
            .filter(|hour| u32::from(*hour) <= LAST_HOUR)?,
        minute: u8::try_from(minute)
            .ok()
            .filter(|minute| u32::from(*minute) <= LAST_MINUTE)?,
        half,
    })
}

/// `om 3`, `at 15`: an hour after a word that announces a time. Not
/// `at 3 Main Street`, and not when more numbers follow.
fn bare_hour(line: &Line, piece: &Piece) -> Option<ClockTime> {
    let next = piece.next;
    let named = line.word(next).is_some_and(words::is_date_word);
    let blocked = match line.kind(next) {
        Some(Kind::Word) => line.glued(next) || (line.capital(next) && !named),
        Some(Kind::Number(_) | Kind::LongNumber) => true,
        Some(Kind::Mark(_)) | None => false,
    };
    if blocked || piece.hour > LAST_HOUR {
        return None;
    }
    let half = if (1..=HALF_DAY_HOURS).contains(&piece.hour) {
        Half::Open
    } else {
        Half::Fixed
    };
    clock_time(piece.hour, piece.minute, half)
}

/// Gives the side of a span that has no `am` or `pm` the half of the side
/// that has: the same one, unless that would turn the span around.
fn borrow_half(bare: &Piece, other: ClockTime, bare_is_start: bool) -> Option<ClockTime> {
    if !(1..=HALF_DAY_HOURS).contains(&bare.hour) {
        return None;
    }
    let other_minutes = u32::from(other.hour) * MINUTES_PER_HOUR + u32::from(other.minute);
    let in_order = |hour: u32| {
        let minutes = hour * MINUTES_PER_HOUR + bare.minute;
        if bare_is_start {
            minutes < other_minutes
        } else {
            minutes > other_minutes
        }
    };
    let base = bare.hour % HALF_DAY_HOURS;
    let same = base
        + if u32::from(other.hour) >= HALF_DAY_HOURS {
            HALF_DAY_HOURS
        } else {
            0
        };
    let flipped = (same + HALF_DAY_HOURS) % (2 * HALF_DAY_HOURS);
    let hour = if in_order(same) || !in_order(flipped) {
        same
    } else {
        flipped
    };
    clock_time(hour, bare.minute, Half::Fixed)
}
