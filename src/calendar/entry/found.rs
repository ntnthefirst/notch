//! What the scanner can find on a line, before it is decided which finds
//! count.

use std::ops::Range;

use crate::calendar::date::{Date, Span};
use crate::calendar::rrule::Rule;

/// The part of the day a word such as `vanavond` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DayPart {
    Morning,
    Afternoon,
    Evening,
}

/// How a clock reading says which half of the day it is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Half {
    /// It says so itself: `3pm`, `15:00`.
    Fixed,
    /// Written as on a 24-hour clock, with an hour a 12-hour clock has as
    /// well: `8u`, `8:30`. Read as written, unless the line names the
    /// afternoon or the evening.
    AsWritten,
    /// On a 12-hour clock: `half 3`, `om 3`.
    Open,
}

/// A reading of the clock as it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ClockTime {
    pub hour: u8,
    pub minute: u8,
    pub half: Half,
}

/// A length of time as people count it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Amount {
    Minutes(u32),
    /// Whole days: for an event without a time these are calendar days.
    Days(u32),
}

impl Amount {
    pub(super) fn span(self) -> Span {
        match self {
            Self::Minutes(minutes) => Span::minutes(i64::from(minutes)),
            Self::Days(days) => Span::days(i64::from(days)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Found {
    Day {
        day: Date,
        part: Option<DayPart>,
    },
    Clock {
        start: ClockTime,
        end: Option<ClockTime>,
    },
    /// `2u`, `1u30`: a time on the 24-hour clock or a length, depending on
    /// what else the line says.
    Hours {
        hours: u32,
        minutes: u32,
    },
    Length(Amount),
    /// This long from now.
    Offset(Amount),
    Repeat {
        rule: Rule,
        part: Option<DayPart>,
    },
}

/// Something found, and the tokens it was read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Candidate {
    pub found: Found,
    pub tokens: Range<usize>,
}
