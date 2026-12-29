//! Weekdays and ISO 8601 weeks. A week runs from Monday to Sunday.

use super::Date;

const DAYS_PER_WEEK: u8 = 7;
/// ISO 8601 puts a week in the year that holds its Thursday.
const THURSDAY_FROM_MONDAY: i64 = 3;
/// 4 January always lies in week 1.
const WEEK_ONE_DAY: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    /// The days of a week in order, Monday first.
    pub const ALL: [Self; 7] = [
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
        Self::Sunday,
    ];

    /// 0 for Monday up to 6 for Sunday.
    pub const fn days_from_monday(self) -> u8 {
        self as u8
    }

    /// The weekday `days` after a Monday; whole weeks are ignored.
    pub const fn from_days_from_monday(days: u8) -> Self {
        Self::ALL[(days % DAYS_PER_WEEK) as usize]
    }

    /// How many days after the most recent `earlier` this weekday falls,
    /// 0 to 6.
    pub const fn days_since(self, earlier: Self) -> u8 {
        (self as u8 + DAYS_PER_WEEK - earlier as u8) % DAYS_PER_WEEK
    }

    pub const fn is_weekend(self) -> bool {
        matches!(self, Self::Saturday | Self::Sunday)
    }
}

/// A week of the ISO 8601 calendar. Its year can differ from the calendar
/// year around New Year: 1 January 2021 lies in week 53 of 2020.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IsoWeek {
    pub year: i32,
    /// 1 to 53.
    pub week: u8,
}

impl Date {
    /// The ISO week this day lies in.
    pub const fn iso_week(self) -> IsoWeek {
        // Every supported week has its Thursday inside the supported years,
        // because the first one starts on a Monday and the last one ends on
        // a Friday.
        let thursday = self.week_start().add_days(THURSDAY_FROM_MONDAY);
        IsoWeek {
            year: thursday.year(),
            week: ((thursday.day_of_year() - 1) / DAYS_PER_WEEK as u16) as u8 + 1,
        }
    }

    /// The given weekday of an ISO week, or `None` when that year has no
    /// such week.
    pub fn from_iso_week(week: IsoWeek, weekday: Weekday) -> Option<Self> {
        let first_monday = Self::new(week.year, 1, WEEK_ONE_DAY)?.week_start();
        let days = i64::from(week.week.checked_sub(1)?) * i64::from(DAYS_PER_WEEK)
            + i64::from(weekday.days_from_monday());
        let date = Self::from_day_number(first_monday.day_number() + days)?;
        (date.iso_week() == week).then_some(date)
    }
}
