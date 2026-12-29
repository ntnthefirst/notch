//! Reads the value of an `RRULE` property.

use super::value;
use crate::calendar::date::{Timestamp, Weekday};
use crate::calendar::limits::MAX_RULE_LIST;
use crate::calendar::rrule::{End, Frequency, Rule, Until, WeekdayNum};

/// Weeks in a year, the furthest a weekday can be counted.
const MAX_WEEKDAY_NUMBER: i8 = 53;
const MAX_MONTH_DAY: i8 = 31;
const MAX_POSITION: i16 = 366;

/// The rule a value spells, or `None` when it makes no sense or uses a part
/// the engine does not expand: repeats within a day, week numbers, days of
/// the year.
pub(super) fn rule(raw: &str) -> Option<Rule> {
    let mut repeats = None;
    let mut rule = Rule::new(Frequency::Daily);
    for part in raw.split(';') {
        let Some((name, value)) = part.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match name.trim().to_ascii_uppercase().as_str() {
            "FREQ" => repeats = Some(frequency(value)?),
            "INTERVAL" => rule.interval = value.parse().ok().filter(|interval| *interval > 0)?,
            "COUNT" => rule.end = End::Count(value.parse().ok()?),
            "UNTIL" => rule.end = End::Until(until(value)?),
            "WKST" => rule.week_start = weekday(value)?,
            "BYDAY" => rule.by_day = list(value, weekday_number)?,
            "BYMONTH" => rule.by_month = list(value, |month| number(month, 1..=12))?,
            "BYMONTHDAY" => rule.by_month_day = list(value, month_day)?,
            "BYSETPOS" => rule.by_set_pos = list(value, position)?,
            "BYWEEKNO" | "BYYEARDAY" | "BYHOUR" | "BYMINUTE" | "BYSECOND" => return None,
            // Extensions of other programs say nothing about the dates.
            _ => {}
        }
    }
    rule.frequency = repeats?;
    Some(rule)
}

fn frequency(value: &str) -> Option<Frequency> {
    match value.to_ascii_uppercase().as_str() {
        "DAILY" => Some(Frequency::Daily),
        "WEEKLY" => Some(Frequency::Weekly),
        "MONTHLY" => Some(Frequency::Monthly),
        "YEARLY" => Some(Frequency::Yearly),
        _ => None,
    }
}

fn until(value: &str) -> Option<Until> {
    if let Some(day) = value::date(value) {
        return Some(Until::Day(day));
    }
    let (reading, utc) = value::date_time(value)?;
    Some(if utc {
        Until::Utc(Timestamp::from_utc(reading))
    } else {
        Until::Local(reading)
    })
}

fn weekday(value: &str) -> Option<Weekday> {
    match value.trim().to_ascii_uppercase().as_str() {
        "MO" => Some(Weekday::Monday),
        "TU" => Some(Weekday::Tuesday),
        "WE" => Some(Weekday::Wednesday),
        "TH" => Some(Weekday::Thursday),
        "FR" => Some(Weekday::Friday),
        "SA" => Some(Weekday::Saturday),
        "SU" => Some(Weekday::Sunday),
        _ => None,
    }
}

/// A weekday with an optional number in front: `MO`, `2TU`, `-1FR`.
fn weekday_number(value: &str) -> Option<WeekdayNum> {
    let value = value.trim();
    let split = value.len().checked_sub(2)?;
    let (number, name) = (value.get(..split)?, value.get(split..)?);
    let nth = if number.is_empty() {
        0
    } else {
        let nth: i8 = number.parse().ok()?;
        if nth == 0 || nth.abs() > MAX_WEEKDAY_NUMBER {
            return None;
        }
        nth
    };
    Some(WeekdayNum {
        nth,
        weekday: weekday(name)?,
    })
}

fn month_day(value: &str) -> Option<i8> {
    let day: i8 = value.trim().parse().ok()?;
    (day != 0 && day.abs() <= MAX_MONTH_DAY).then_some(day)
}

fn position(value: &str) -> Option<i16> {
    let position: i16 = value.trim().parse().ok()?;
    (position != 0 && position.abs() <= MAX_POSITION).then_some(position)
}

fn number(value: &str, allowed: std::ops::RangeInclusive<u8>) -> Option<u8> {
    value
        .trim()
        .parse()
        .ok()
        .filter(|number| allowed.contains(number))
}

/// A comma-separated list. One bad value spoils the list: a rule that is
/// half understood would put events on the wrong days.
fn list<T>(value: &str, item: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    let items: Option<Vec<T>> = value
        .split(',')
        .filter(|text| !text.trim().is_empty())
        .take(MAX_RULE_LIST + 1)
        .map(item)
        .collect();
    items.filter(|items| items.len() <= MAX_RULE_LIST)
}
