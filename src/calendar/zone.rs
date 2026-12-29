//! Time zones as the calendar sees them.
//!
//! A [`Zones`] knows zones by name and answers two questions about them: how
//! far a zone's clocks are from UTC at an instant, and which instant a clock
//! reading in that zone stands for. The second has no single answer when
//! clocks jump: [`LocalTime`] says what happened and picks the instant
//! RFC 5545 prescribes.
//!
//! Three sources live here, none of which touches Windows: fixed offsets,
//! zones described by yearly rules as in an iCalendar `VTIMEZONE`, and the
//! arithmetic for zones described one year at a time, which is how Windows
//! hands them out.

mod fixed;
mod rule;
mod yearly;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_rule;

pub use fixed::FixedZones;
pub use rule::{DayRule, NamedZones, Observance, Repeat, RuleZone};
pub use yearly::{DaylightPeriod, YearOffsets, offset_by_year};

use super::date::{DateTime, Span, Timestamp};

/// Offsets are always less than a day; real ones stay within 14 hours.
const OFFSET_LIMIT_SECONDS: i32 = 86_400;
/// How far either side of a clock reading to look for the offsets around
/// it. More than the largest offset plus the largest jump, and less than
/// the time between two changes in any zone.
const PROBE: Span = Span::hours(24);

/// How far a zone's clocks are ahead of UTC; negative west of Greenwich.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcOffset(i32);

impl UtcOffset {
    pub const UTC: Self = Self(0);

    /// The offset of this many seconds, or `None` for a day or more.
    pub const fn from_seconds(seconds: i32) -> Option<Self> {
        if seconds <= -OFFSET_LIMIT_SECONDS || seconds >= OFFSET_LIMIT_SECONDS {
            return None;
        }
        Some(Self(seconds))
    }

    pub const fn as_seconds(self) -> i32 {
        self.0
    }

    pub const fn span(self) -> Span {
        Span::seconds(self.0 as i64)
    }

    /// What a clock this far ahead of UTC shows at an instant.
    pub const fn local(self, at: Timestamp) -> DateTime {
        at.plus(self.span()).utc()
    }

    /// The instant at which a clock this far ahead of UTC shows `local`.
    pub const fn instant(self, local: DateTime) -> Timestamp {
        Timestamp::from_utc(local).plus(Span::seconds(-(self.0 as i64)))
    }
}

/// What a clock reading means in a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalTime {
    /// The clock shows this reading exactly once.
    Single(Timestamp),
    /// The clock never shows this reading: it was skipped when the clocks
    /// went forward. The instant is the reading taken with the offset from
    /// before the jump, so 02:30 in a skipped hour means 03:30 after it.
    Gap(Timestamp),
    /// The clock shows this reading twice, because the clocks went back.
    Overlap { first: Timestamp, second: Timestamp },
}

impl LocalTime {
    /// The one instant to use: the first of two, and the shifted one for a
    /// skipped reading. This is what RFC 5545 asks for in both cases.
    pub const fn instant(self) -> Timestamp {
        match self {
            Self::Single(instant) | Self::Gap(instant) => instant,
            Self::Overlap { first, .. } => first,
        }
    }
}

/// A source of time zone data.
pub trait Zones {
    /// The offset of the named zone at an instant, or `None` when this
    /// source does not know the zone.
    fn offset_at(&self, zone: &str, at: Timestamp) -> Option<UtcOffset>;

    /// The instant a clock reading in the named zone stands for, or `None`
    /// when this source does not know the zone.
    fn to_utc(&self, zone: &str, local: DateTime) -> Option<LocalTime> {
        resolve_local(local, |at| self.offset_at(zone, at))
    }

    /// What clocks in the named zone show at an instant.
    fn to_local(&self, zone: &str, at: Timestamp) -> Option<DateTime> {
        Some(self.offset_at(zone, at)?.local(at))
    }
}

/// Finds the instant behind a clock reading, given only the offset of the
/// zone at any instant. `None` when `offset_at` has no answer.
pub fn resolve_local(
    local: DateTime,
    offset_at: impl Fn(Timestamp) -> Option<UtcOffset>,
) -> Option<LocalTime> {
    let naive = Timestamp::from_utc(local);
    let before = offset_at(naive.plus(-PROBE))?;
    let after = offset_at(naive.plus(PROBE))?;
    if before == after {
        return Some(LocalTime::Single(before.instant(local)));
    }
    // The offset changes near this reading. Each candidate instant is real
    // only if the zone indeed has that offset at that instant.
    let early = before.instant(local);
    let late = after.instant(local);
    let early_is_real = offset_at(early)? == before;
    let late_is_real = offset_at(late)? == after;
    Some(match (early_is_real, late_is_real) {
        (true, true) => LocalTime::Overlap {
            first: early.min(late),
            second: early.max(late),
        },
        (true, false) => LocalTime::Single(early),
        (false, true) => LocalTime::Single(late),
        (false, false) => LocalTime::Gap(early),
    })
}

/// Two sources as one: `then` is asked only about zones `first` does not
/// know.
#[derive(Clone, Copy)]
pub struct Layered<'a> {
    pub first: &'a dyn Zones,
    pub then: &'a dyn Zones,
}

impl Zones for Layered<'_> {
    fn offset_at(&self, zone: &str, at: Timestamp) -> Option<UtcOffset> {
        self.first
            .offset_at(zone, at)
            .or_else(|| self.then.offset_at(zone, at))
    }
}

/// Areas of the IANA time zone database. A zone name starts with one.
const AREAS: [&str; 11] = [
    "Africa",
    "America",
    "Antarctica",
    "Arctic",
    "Asia",
    "Atlantic",
    "Australia",
    "Europe",
    "Indian",
    "Pacific",
    "Etc",
];

/// Strips the vendor prefix some programs put before a zone name, as in
/// `/mozilla.org/20050126_1/Europe/Brussels`. Other names come back as they
/// are.
pub fn plain_id(id: &str) -> &str {
    if !id.starts_with('/') {
        return id;
    }
    let mut rest = id;
    while let Some(slash) = rest.find('/') {
        rest = &rest[slash + 1..];
        let area = rest.split('/').next().unwrap_or(rest);
        if AREAS.contains(&area) && rest.len() > area.len() {
            return rest;
        }
    }
    id
}
