//! Repeat rules and what they expand to.
//!
//! A [`Rule`] is the `RRULE` of RFC 5545 with the parts calendars use in
//! practice: daily, weekly, monthly and yearly repeats, narrowed or widened
//! by weekday, day of the month, month and position. [`expand`] walks one
//! rule on a single clock; [`occurrences`] works out when the events of a
//! calendar take place, with their zones, exceptions and replacements.

mod expand;
mod occurrences;
mod period;

#[cfg(test)]
mod tests_expand;
#[cfg(test)]
mod tests_monthly;
#[cfg(test)]
mod tests_occurrences;
#[cfg(test)]
mod tests_yearly;
#[cfg(test)]
mod tests_zones;

pub use expand::expand;
pub use occurrences::{Occurrence, OccurrenceTime, occurrences};

use super::date::{Date, DateTime, Timestamp, Weekday};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// Where a rule stops, as the rule spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    /// Through the whole of this day.
    Day(Date),
    /// A reading of the clock the event itself is on.
    Local(DateTime),
    Utc(Timestamp),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Never,
    /// After this many occurrences, the first one included.
    Count(u32),
    Until(Until),
}

/// A weekday, optionally a particular one of its period: the 2nd Tuesday,
/// the last Friday.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeekdayNum {
    /// 0 for every such weekday; 1 for the first, -1 for the last.
    pub nth: i8,
    pub weekday: Weekday,
}

impl WeekdayNum {
    pub const fn every(weekday: Weekday) -> Self {
        Self { nth: 0, weekday }
    }

    pub const fn nth(nth: i8, weekday: Weekday) -> Self {
        Self { nth, weekday }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub frequency: Frequency,
    /// Every how many days, weeks, months or years; at least 1.
    pub interval: u32,
    pub end: End,
    /// Months, 1 to 12.
    pub by_month: Vec<u8>,
    /// Days of the month; negative counts from the end, -1 being the last.
    pub by_month_day: Vec<i8>,
    pub by_day: Vec<WeekdayNum>,
    /// Which of the occurrences of one period to keep, counted from 1, or
    /// from the end when negative.
    pub by_set_pos: Vec<i16>,
    /// The day a week starts on, which matters for rules that skip weeks.
    pub week_start: Weekday,
}

impl Rule {
    /// A rule that repeats every day, week, month or year, for ever.
    pub fn new(frequency: Frequency) -> Self {
        Self {
            frequency,
            interval: 1,
            end: End::Never,
            by_month: Vec::new(),
            by_month_day: Vec::new(),
            by_day: Vec::new(),
            by_set_pos: Vec::new(),
            week_start: Weekday::Monday,
        }
    }
}
