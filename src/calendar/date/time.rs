//! Times of day, civil date-times, lengths of time and UTC instants, all in
//! whole seconds.

use std::ops::{Add, Neg, Sub};
use std::time::{SystemTime, UNIX_EPOCH};

use super::Date;

const SECONDS_PER_MINUTE: i64 = 60;
const SECONDS_PER_HOUR: i64 = 3_600;
const SECONDS_PER_DAY: i64 = 86_400;
const SECONDS_PER_WEEK: i64 = 604_800;

/// A time of day on a 24-hour clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time {
    hour: u8,
    minute: u8,
    second: u8,
}

impl Time {
    pub const MIDNIGHT: Self = Self {
        hour: 0,
        minute: 0,
        second: 0,
    };

    /// The given time, or `None` when a clock cannot show it.
    pub const fn new(hour: u8, minute: u8, second: u8) -> Option<Self> {
        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        Some(Self {
            hour,
            minute,
            second,
        })
    }

    pub const fn hour(self) -> u8 {
        self.hour
    }

    pub const fn minute(self) -> u8 {
        self.minute
    }

    pub const fn second(self) -> u8 {
        self.second
    }

    pub const fn seconds_from_midnight(self) -> u32 {
        self.hour as u32 * SECONDS_PER_HOUR as u32
            + self.minute as u32 * SECONDS_PER_MINUTE as u32
            + self.second as u32
    }

    /// The time this many seconds after midnight; whole days are ignored.
    pub const fn from_seconds_from_midnight(seconds: u32) -> Self {
        let seconds = seconds % SECONDS_PER_DAY as u32;
        Self {
            hour: (seconds / SECONDS_PER_HOUR as u32) as u8,
            minute: (seconds % SECONDS_PER_HOUR as u32 / SECONDS_PER_MINUTE as u32) as u8,
            second: (seconds % SECONDS_PER_MINUTE as u32) as u8,
        }
    }
}

/// A signed length of time in whole seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span(i64);

impl Span {
    pub const ZERO: Self = Self(0);

    pub const fn seconds(seconds: i64) -> Self {
        Self(seconds)
    }

    pub const fn minutes(minutes: i64) -> Self {
        Self(minutes.saturating_mul(SECONDS_PER_MINUTE))
    }

    pub const fn hours(hours: i64) -> Self {
        Self(hours.saturating_mul(SECONDS_PER_HOUR))
    }

    /// Days of exactly 24 hours.
    pub const fn days(days: i64) -> Self {
        Self(days.saturating_mul(SECONDS_PER_DAY))
    }

    pub const fn weeks(weeks: i64) -> Self {
        Self(weeks.saturating_mul(SECONDS_PER_WEEK))
    }

    pub const fn as_seconds(self) -> i64 {
        self.0
    }

    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }
}

impl Add for Span {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

impl Sub for Span {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl Neg for Span {
    type Output = Self;

    fn neg(self) -> Self {
        Self(self.0.saturating_neg())
    }
}

/// A day and a time on the clock, without a zone: what a wall clock and a
/// wall calendar show together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTime {
    date: Date,
    time: Time,
}

impl DateTime {
    pub const MIN: Self = Self::new(Date::MIN, Time::MIDNIGHT);
    pub const MAX: Self = Self::new(
        Date::MAX,
        Time {
            hour: 23,
            minute: 59,
            second: 59,
        },
    );

    pub const fn new(date: Date, time: Time) -> Self {
        Self { date, time }
    }

    pub const fn date(self) -> Date {
        self.date
    }

    pub const fn time(self) -> Time {
        self.time
    }

    /// Seconds on the clock since 1970-01-01 00:00:00, every day counted as
    /// 24 hours.
    const fn clock_seconds(self) -> i64 {
        self.date.day_number() * SECONDS_PER_DAY + self.time.seconds_from_midnight() as i64
    }

    const fn from_clock_seconds(seconds: i64) -> Self {
        let Some(date) = Date::from_day_number(seconds.div_euclid(SECONDS_PER_DAY)) else {
            return if seconds < 0 { Self::MIN } else { Self::MAX };
        };
        let time = Time::from_seconds_from_midnight(seconds.rem_euclid(SECONDS_PER_DAY) as u32);
        Self::new(date, time)
    }

    /// This moment on the clock moved by `span`, every day counted as 24
    /// hours. Stops at the first or last supported moment.
    pub const fn plus(self, span: Span) -> Self {
        Self::from_clock_seconds(self.clock_seconds().saturating_add(span.0))
    }

    /// The length of time on the clock from `earlier` to this moment.
    pub const fn since(self, earlier: Self) -> Span {
        Span(self.clock_seconds() - earlier.clock_seconds())
    }
}

/// An instant: seconds since 1970-01-01 00:00:00 UTC, leap seconds ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(i64);

impl Timestamp {
    pub const fn from_unix_seconds(seconds: i64) -> Self {
        Self(seconds)
    }

    pub const fn unix_seconds(self) -> i64 {
        self.0
    }

    /// The instant a clock set to UTC shows the given date and time.
    pub const fn from_utc(utc: DateTime) -> Self {
        Self(utc.clock_seconds())
    }

    /// What a clock set to UTC shows at this instant.
    pub const fn utc(self) -> DateTime {
        DateTime::from_clock_seconds(self.0)
    }

    /// The instant a system clock reading stands for.
    pub fn from_system_time(time: SystemTime) -> Self {
        let seconds = match time.duration_since(UNIX_EPOCH) {
            Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
            Err(before) => {
                // Whole seconds round down, so a reading just before the
                // epoch belongs to second -1.
                let gap = before.duration();
                let whole = i64::try_from(gap.as_secs()).unwrap_or(i64::MAX);
                let partial = i64::from(gap.subsec_nanos() > 0);
                whole.saturating_add(partial).saturating_neg()
            }
        };
        Self(seconds)
    }

    pub const fn plus(self, span: Span) -> Self {
        Self(self.0.saturating_add(span.0))
    }

    /// The length of time from `earlier` to this instant.
    pub const fn since(self, earlier: Self) -> Span {
        Span(self.0.saturating_sub(earlier.0))
    }
}
