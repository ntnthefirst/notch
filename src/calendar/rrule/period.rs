//! The periods a rule steps through (days, weeks, months or years) and the
//! days it picks inside one of them.

use super::{Frequency, Rule, WeekdayNum};
use crate::calendar::date::{Date, MAX_YEAR, Weekday};

const DAYS_PER_WEEK: i64 = 7;
const MONTHS: std::ops::RangeInclusive<u8> = 1..=12;

/// One step of a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Period {
    Day(Date),
    /// The seven days from this day number on. Kept as a number because the
    /// very first week may begin before the first supported day.
    Week(i64),
    /// The month that starts on this day.
    Month(Date),
    Year(i32),
}

impl Period {
    /// The day number on which the period begins.
    pub(super) fn first_day_number(self) -> i64 {
        match self {
            Self::Day(day) | Self::Month(day) => day.day_number(),
            Self::Week(first) => first,
            Self::Year(year) => {
                Date::new(year, 1, 1).map_or(Date::MAX.day_number(), Date::day_number)
            }
        }
    }

    /// Fills `days` with the days the rule picks in this period, in order.
    /// `start` is the first occurrence, which supplies whatever the rule
    /// leaves open.
    pub(super) fn days(self, rule: &Rule, start: Date, days: &mut Vec<Date>) {
        days.clear();
        match self {
            Self::Day(day) => days.push(day),
            Self::Week(first) => week_days(rule, start, first, days),
            Self::Month(first) => month_days(rule, start, first, days),
            Self::Year(year) => year_days(rule, start, year, days),
        }
        days.retain(|day| passes_limits(rule, *day));
        days.sort_unstable();
        days.dedup();
        keep_positions(&rule.by_set_pos, days);
    }
}

/// Where the periods of a rule lie.
pub(super) struct Periods {
    frequency: Frequency,
    interval: i64,
    /// The first day of the period that holds the first occurrence.
    anchor: Date,
    /// The same as a day number; for weeks it may precede `anchor`.
    anchor_day: i64,
}

impl Periods {
    pub(super) fn new(rule: &Rule, start: Date) -> Self {
        let into_week = i64::from(start.weekday().days_since(rule.week_start));
        let anchor = match rule.frequency {
            Frequency::Daily | Frequency::Weekly => start,
            Frequency::Monthly => start.first_of_month(),
            Frequency::Yearly => start
                .first_of_month()
                .add_months(1 - i32::from(start.month())),
        };
        let anchor_day = match rule.frequency {
            Frequency::Weekly => start.day_number() - into_week,
            _ => anchor.day_number(),
        };
        Self {
            frequency: rule.frequency,
            interval: i64::from(rule.interval.max(1)),
            anchor,
            anchor_day,
        }
    }

    /// The period `index` steps after the first one, or `None` once it lies
    /// past the last supported day.
    pub(super) fn nth(&self, index: i64) -> Option<Period> {
        let step = index.checked_mul(self.interval)?;
        match self.frequency {
            Frequency::Daily => {
                Date::from_day_number(self.anchor_day.checked_add(step)?).map(Period::Day)
            }
            Frequency::Weekly => {
                let days = step.checked_mul(DAYS_PER_WEEK)?;
                let first = self.anchor_day.checked_add(days)?;
                (first <= Date::MAX.day_number()).then_some(Period::Week(first))
            }
            Frequency::Monthly => {
                let month = self.anchor.add_months(i32::try_from(step).ok()?);
                // Past the last supported month the addition stops short.
                (month.months_since(self.anchor) == step).then_some(Period::Month(month))
            }
            Frequency::Yearly => {
                let year = i64::from(self.anchor.year()).checked_add(step)?;
                let year = i32::try_from(year).ok().filter(|year| *year <= MAX_YEAR)?;
                Some(Period::Year(year))
            }
        }
    }

    /// The index of the period a day lies in, or of the last period before
    /// it; 0 for a day before the first period.
    pub(super) fn index_of(&self, day: Date) -> i64 {
        let units = match self.frequency {
            Frequency::Daily => day.day_number() - self.anchor_day,
            Frequency::Weekly => (day.day_number() - self.anchor_day).div_euclid(DAYS_PER_WEEK),
            Frequency::Monthly => day.months_since(self.anchor),
            Frequency::Yearly => i64::from(day.year() - self.anchor.year()),
        };
        units.div_euclid(self.interval).max(0)
    }
}

/// The parts of a rule that only ever remove days.
fn passes_limits(rule: &Rule, day: Date) -> bool {
    let month_fits = rule.by_month.is_empty() || rule.by_month.contains(&day.month());
    let narrow_by_month_day = matches!(rule.frequency, Frequency::Daily | Frequency::Weekly);
    let month_day_fits = !narrow_by_month_day
        || rule.by_month_day.is_empty()
        || rule
            .by_month_day
            .iter()
            .any(|wanted| month_day(day, *wanted) == Some(day));
    let weekday_fits = rule.frequency != Frequency::Daily
        || rule.by_day.is_empty()
        || rule.by_day.iter().any(|by| by.weekday == day.weekday());
    month_fits && month_day_fits && weekday_fits
}

/// The day of `month`'s month that a day number names; negative numbers
/// count from the end of the month.
fn month_day(month: Date, wanted: i8) -> Option<Date> {
    if wanted > 0 {
        return month.with_day(wanted.unsigned_abs());
    }
    let from_end = month.days_in_month().checked_sub(wanted.unsigned_abs())?;
    month.with_day(from_end.checked_add(1)?)
}

fn week_days(rule: &Rule, start: Date, first: i64, days: &mut Vec<Date>) {
    let any_day = rule.by_day.is_empty() && !rule.by_month_day.is_empty();
    let wanted = |weekday: Weekday| {
        if rule.by_day.is_empty() {
            any_day || weekday == start.weekday()
        } else {
            rule.by_day.iter().any(|by| by.weekday == weekday)
        }
    };
    days.extend(
        (0..DAYS_PER_WEEK)
            .filter_map(|offset| Date::from_day_number(first.checked_add(offset)?))
            .filter(|day| wanted(day.weekday())),
    );
}

fn month_days(rule: &Rule, start: Date, first: Date, days: &mut Vec<Date>) {
    if !rule.by_month_day.is_empty() {
        days.extend(
            rule.by_month_day
                .iter()
                .filter_map(|wanted| month_day(first, *wanted))
                .filter(|day| rule.by_day.is_empty() || fits_weekday_of_month(&rule.by_day, *day)),
        );
    } else if !rule.by_day.is_empty() {
        for by in &rule.by_day {
            weekdays_of_month(*by, first, days);
        }
    } else {
        // "Monthly on the 31st" skips the months that have no 31st.
        days.extend(first.with_day(start.day()));
    }
}

fn weekdays_of_month(by: WeekdayNum, first: Date, days: &mut Vec<Date>) {
    let nth = |nth| Date::nth_weekday_of_month(first.year(), first.month(), by.weekday, nth);
    if by.nth == 0 {
        days.extend((1..=5).filter_map(nth));
    } else {
        days.extend(nth(by.nth));
    }
}

fn fits_weekday_of_month(by_day: &[WeekdayNum], day: Date) -> bool {
    by_day.iter().any(|by| {
        let nth = Date::nth_weekday_of_month(day.year(), day.month(), by.weekday, by.nth);
        by.weekday == day.weekday() && (by.nth == 0 || nth == Some(day))
    })
}

fn year_days(rule: &Rule, start: Date, year: i32, days: &mut Vec<Date>) {
    let whole_year_weekdays =
        rule.by_month.is_empty() && rule.by_month_day.is_empty() && !rule.by_day.is_empty();
    if whole_year_weekdays {
        for by in &rule.by_day {
            weekdays_of_year(*by, year, days);
        }
        return;
    }
    let only_start_month = rule.by_month.is_empty() && rule.by_month_day.is_empty();
    let months = MONTHS.filter(|month| {
        if only_start_month {
            *month == start.month()
        } else {
            rule.by_month.is_empty() || rule.by_month.contains(month)
        }
    });
    for month in months {
        if let Some(first) = Date::new(year, month, 1) {
            month_days(rule, start, first, days);
        }
    }
}

/// Weekdays counted through a whole year: every Monday, the 20th Monday,
/// the last Friday.
fn weekdays_of_year(by: WeekdayNum, year: i32, days: &mut Vec<Date>) {
    let (Some(first), Some(last)) = (Date::new(year, 1, 1), Date::new(year, 12, 31)) else {
        return;
    };
    let earliest = first.day_number() + i64::from(by.weekday.days_since(first.weekday()));
    let latest = last.day_number() - i64::from(last.weekday().days_since(by.weekday));
    let in_year = |number: i64| Date::from_day_number(number).filter(|day| day.year() == year);
    match by.nth {
        0 => {
            let weeks = (latest - earliest) / DAYS_PER_WEEK;
            days.extend((0..=weeks).filter_map(|week| in_year(earliest + week * DAYS_PER_WEEK)));
        }
        nth if nth > 0 => days.extend(in_year(earliest + (i64::from(nth) - 1) * DAYS_PER_WEEK)),
        nth => days.extend(in_year(latest + (i64::from(nth) + 1) * DAYS_PER_WEEK)),
    }
}

/// Keeps only the days at the given positions, counted from 1, or from the
/// end when negative. No positions keeps everything.
fn keep_positions(positions: &[i16], days: &mut Vec<Date>) {
    if positions.is_empty() {
        return;
    }
    let count = days.len();
    let index_of = |position: i16| {
        let from_start = usize::from(position.unsigned_abs()).checked_sub(1)?;
        let index = if position > 0 {
            from_start
        } else {
            count.checked_sub(1)?.checked_sub(from_start)?
        };
        (index < count).then_some(index)
    };
    let mut kept: Vec<usize> = positions.iter().filter_map(|p| index_of(*p)).collect();
    kept.sort_unstable();
    kept.dedup();
    let mut index = 0;
    days.retain(|_| {
        let keep = kept.binary_search(&index).is_ok();
        index += 1;
        keep
    });
}
