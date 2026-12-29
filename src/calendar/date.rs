//! Civil dates and times of the proleptic Gregorian calendar.
//!
//! Plain arithmetic only: no clock, no time zone, no Windows. Weeks start on
//! Monday. Arithmetic that would leave the supported years stops at
//! [`Date::MIN`] or [`Date::MAX`] instead of failing, so callers never have
//! to handle an error for a date nobody will ever see.

mod time;
mod week;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_time;

pub use time::{DateTime, Span, Time, Timestamp};
pub use week::{IsoWeek, Weekday};

/// The first year a [`Date`] can hold.
pub const MIN_YEAR: i32 = 1;
/// The last year a [`Date`] can hold: the largest an iCalendar date can spell.
pub const MAX_YEAR: i32 = 9999;

const MONTHS_PER_YEAR: i64 = 12;
const DAYS_PER_WEEK: i64 = 7;
/// Days from 0000-03-01 to 1970-01-01, the shift between the internal count
/// of the conversion and day numbers.
const EPOCH_SHIFT: i64 = 719_468;
const DAYS_PER_ERA: i64 = 146_097;
const YEARS_PER_ERA: i64 = 400;

/// A calendar day, without a time or a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i16,
    month: u8,
    day: u8,
}

impl Date {
    pub const MIN: Self = Self {
        year: MIN_YEAR as i16,
        month: 1,
        day: 1,
    };
    pub const MAX: Self = Self {
        year: MAX_YEAR as i16,
        month: 12,
        day: 31,
    };

    /// The given day, or `None` when the calendar has no such day.
    pub const fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if year < MIN_YEAR || year > MAX_YEAR || month < 1 || month > 12 {
            return None;
        }
        if day < 1 || day > month_length(year, month) {
            return None;
        }
        Some(Self {
            year: year as i16,
            month,
            day,
        })
    }

    pub const fn year(self) -> i32 {
        self.year as i32
    }

    /// The month, 1 to 12.
    pub const fn month(self) -> u8 {
        self.month
    }

    /// The day of the month, 1 to 31.
    pub const fn day(self) -> u8 {
        self.day
    }

    /// Days since 1970-01-01, negative before it.
    pub const fn day_number(self) -> i64 {
        // Counting years from March puts the leap day at the end of the
        // year, which makes every month start a fixed number of days in.
        let month = self.month as i64;
        let year = self.year as i64 - if month <= 2 { 1 } else { 0 };
        let era = year.div_euclid(YEARS_PER_ERA);
        let year_of_era = year.rem_euclid(YEARS_PER_ERA);
        let shifted_month = if month > 2 { month - 3 } else { month + 9 };
        let day_of_year = (153 * shifted_month + 2) / 5 + self.day as i64 - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * DAYS_PER_ERA + day_of_era - EPOCH_SHIFT
    }

    /// The day with this day number, or `None` outside the supported years.
    pub const fn from_day_number(number: i64) -> Option<Self> {
        if number < Self::MIN.day_number() || number > Self::MAX.day_number() {
            return None;
        }
        let shifted = number + EPOCH_SHIFT;
        let era = shifted.div_euclid(DAYS_PER_ERA);
        let day_of_era = shifted.rem_euclid(DAYS_PER_ERA);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        let year = year_of_era + era * YEARS_PER_ERA + if month <= 2 { 1 } else { 0 };
        Some(Self {
            year: year as i16,
            month: month as u8,
            day: day as u8,
        })
    }

    pub const fn weekday(self) -> Weekday {
        // 1970-01-01 was a Thursday, three days after a Monday.
        Weekday::from_days_from_monday((self.day_number() + 3).rem_euclid(DAYS_PER_WEEK) as u8)
    }

    /// This day moved by `days`, stopping at the first or last supported day.
    pub const fn add_days(self, days: i64) -> Self {
        let number = self.day_number().saturating_add(days);
        match Self::from_day_number(number) {
            Some(date) => date,
            None if days < 0 => Self::MIN,
            None => Self::MAX,
        }
    }

    /// Days from `earlier` to this day, negative when this day comes first.
    pub const fn days_since(self, earlier: Self) -> i64 {
        self.day_number() - earlier.day_number()
    }

    /// The same day of the month `months` later (or earlier). A day the
    /// target month lacks becomes its last day: 31 January plus one month is
    /// the last day of February.
    pub const fn add_months(self, months: i32) -> Self {
        let index = self.month_index() + months as i64;
        let year = index.div_euclid(MONTHS_PER_YEAR);
        if year < MIN_YEAR as i64 {
            return Self::MIN;
        }
        if year > MAX_YEAR as i64 {
            return Self::MAX;
        }
        let month = index.rem_euclid(MONTHS_PER_YEAR) as u8 + 1;
        let length = month_length(year as i32, month);
        Self {
            year: year as i16,
            month,
            day: if self.day < length { self.day } else { length },
        }
    }

    /// The same day `years` later (or earlier); 29 February becomes
    /// 28 February in a year without a leap day.
    pub const fn add_years(self, years: i32) -> Self {
        self.add_months(years.saturating_mul(MONTHS_PER_YEAR as i32))
    }

    /// Calendar months from the month of `earlier` to this day's month,
    /// whatever the days: 1 for 1 February since 31 January.
    pub const fn months_since(self, earlier: Self) -> i64 {
        self.month_index() - earlier.month_index()
    }

    /// Months since the start of year zero, for month arithmetic.
    const fn month_index(self) -> i64 {
        self.year as i64 * MONTHS_PER_YEAR + self.month as i64 - 1
    }

    pub const fn first_of_month(self) -> Self {
        Self {
            year: self.year,
            month: self.month,
            day: 1,
        }
    }

    pub const fn last_of_month(self) -> Self {
        Self {
            year: self.year,
            month: self.month,
            day: self.days_in_month(),
        }
    }

    /// How many days this day's month has.
    pub const fn days_in_month(self) -> u8 {
        month_length(self.year as i32, self.month)
    }

    /// Another day of the same month, or `None` when the month lacks it.
    pub const fn with_day(self, day: u8) -> Option<Self> {
        Self::new(self.year as i32, self.month, day)
    }

    /// The day of the year, 1 to 366.
    pub const fn day_of_year(self) -> u16 {
        let first = Self {
            year: self.year,
            month: 1,
            day: 1,
        };
        (self.days_since(first) + 1) as u16
    }

    /// The Monday on or before this day.
    pub const fn week_start(self) -> Self {
        self.add_days(-(self.weekday().days_from_monday() as i64))
    }

    /// The `nth` given weekday of a month: 1 is the first, -1 the last, -2
    /// the one before it. `None` when the month has no such day.
    pub const fn nth_weekday_of_month(
        year: i32,
        month: u8,
        weekday: Weekday,
        nth: i8,
    ) -> Option<Self> {
        let Some(first) = Self::new(year, month, 1) else {
            return None;
        };
        let length = first.days_in_month() as i64;
        let day = if nth > 0 {
            let offset = weekday.days_since(first.weekday()) as i64;
            1 + offset + (nth as i64 - 1) * DAYS_PER_WEEK
        } else if nth < 0 {
            let last = first.last_of_month();
            let offset = last.weekday().days_since(weekday) as i64;
            length - offset + (nth as i64 + 1) * DAYS_PER_WEEK
        } else {
            return None;
        };
        if day < 1 || day > length {
            return None;
        }
        first.with_day(day as u8)
    }

    /// This day at the given time.
    pub const fn at(self, time: Time) -> DateTime {
        DateTime::new(self, time)
    }

    /// The first moment of this day.
    pub const fn midnight(self) -> DateTime {
        DateTime::new(self, Time::MIDNIGHT)
    }
}

/// Whether the year has a 29 February.
pub const fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Length of a month. Callers pass a month that is already known to be valid.
const fn month_length(year: i32, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 31,
    }
}
