//! The time left until a date.
//!
//! Everything is counted on the user's own clock: a countdown to a date
//! ends when the clock on the wall shows that date. The host passes the
//! local time in. Across a change to or from summer time the hours are
//! therefore off by one until the change has happened, which is how a
//! person counts the hours to a date as well.

use crate::json::{Number, Object, Value};

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// A date and a time of day on the user's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment {
    /// Seconds since the start of 1970 on that same clock.
    seconds: i64,
}

impl Moment {
    /// Gives nothing for a date that does not exist, such as 30 February,
    /// or a year outside 1 to 9999.
    pub fn new(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> Option<Self> {
        let valid = (1..=9999).contains(&year)
            && (1..=12).contains(&month)
            && (1..=days_in_month(year, month)).contains(&day)
            && hour < 24
            && minute < 60
            && second < 60;
        valid.then(|| Self {
            seconds: days_from_civil(i64::from(year), i64::from(month), i64::from(day)) * DAY
                + i64::from(hour) * HOUR
                + i64::from(minute) * MINUTE
                + i64::from(second),
        })
    }

    /// Reads `2027-01-31`, `2027-01-31T09:30` or `2027-01-31T09:30:15`. A
    /// space may stand in for the `T`. A date alone means its first second.
    pub fn parse(text: &str) -> Option<Self> {
        let (date, time) = match text.split_once(['T', ' ']) {
            Some((date, time)) => (date, Some(time)),
            None => (text, None),
        };
        let [year, month, day] = numbers(date, '-', &[4, 2, 2])?[..] else {
            return None;
        };
        let (hour, minute, second) = match time {
            None => (0, 0, 0),
            Some(time) => match numbers(time, ':', &[2, 2, 2]).as_deref() {
                Some([hour, minute, second]) => (*hour, *minute, *second),
                _ => match numbers(time, ':', &[2, 2])?[..] {
                    [hour, minute] => (hour, minute, 0),
                    _ => return None,
                },
            },
        };
        Self::new(i32::try_from(year).ok()?, month, day, hour, minute, second)
    }
}

/// Splits `text` at `separator` into numbers that have exactly the given
/// numbers of digits.
fn numbers(text: &str, separator: char, digits: &[usize]) -> Option<Vec<u32>> {
    let parts: Vec<&str> = text.split(separator).collect();
    if parts.len() != digits.len() {
        return None;
    }
    parts
        .iter()
        .zip(digits)
        .map(|(part, digits)| {
            let plain = part.len() == *digits && part.bytes().all(|byte| byte.is_ascii_digit());
            plain.then(|| part.parse().ok()).flatten()
        })
        .collect()
}

const fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

const fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 31,
    }
}

/// Days from 1970-01-01 to the given date. Years are counted from March,
/// which puts the leap day at the end and makes every 400 years alike.
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month_from_march = (month + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// What to count down to, and optionally from when, so that a bar or a
/// ring can show how far along the wait is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Countdown {
    pub to: Moment,
    pub from: Option<Moment>,
}

/// The data a countdown gives its widget at `now`.
///
/// `days`, `hours`, `minutes` and `seconds` together are the time left;
/// `total_hours`, `total_minutes` and `total_seconds` each are all of it
/// in one unit. `passed` tells whether the date is behind us, and then
/// every number is zero. `percent` is there when the countdown has a start.
pub fn data(countdown: &Countdown, now: Moment) -> Value {
    let left = (countdown.to.seconds - now.seconds).max(0);
    let mut object = Object::new();
    object.insert("days", left / DAY);
    object.insert("hours", left % DAY / HOUR);
    object.insert("minutes", left % HOUR / MINUTE);
    object.insert("seconds", left % MINUTE);
    object.insert("total_hours", left / HOUR);
    object.insert("total_minutes", left / MINUTE);
    object.insert("total_seconds", left);
    object.insert("passed", now >= countdown.to);
    let percent = countdown
        .from
        .filter(|from| *from < countdown.to)
        .and_then(|from| {
            let whole = (countdown.to.seconds - from.seconds) as f64;
            let done = (now.seconds - from.seconds).clamp(0, countdown.to.seconds - from.seconds);
            Number::from_f64(100.0 * done as f64 / whole)
        });
    if let Some(percent) = percent {
        object.insert("percent", percent);
    }
    Value::Object(object)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Moment {
        Moment::parse(text).unwrap()
    }

    fn left(to: &str, now: &str) -> Value {
        let countdown = Countdown {
            to: at(to),
            from: None,
        };
        data(&countdown, at(now))
    }

    fn whole(value: &Value, key: &str) -> i64 {
        value.lookup(key).and_then(Value::as_i64).unwrap()
    }

    #[test]
    fn dates_are_read_with_and_without_a_time() {
        assert_eq!(at("2027-01-31"), Moment::new(2027, 1, 31, 0, 0, 0).unwrap());
        assert_eq!(
            at("2027-01-31T09:30"),
            Moment::new(2027, 1, 31, 9, 30, 0).unwrap()
        );
        assert_eq!(
            at("2027-01-31 09:30"),
            Moment::new(2027, 1, 31, 9, 30, 0).unwrap()
        );
        assert_eq!(
            at("2027-01-31T23:59:59"),
            Moment::new(2027, 1, 31, 23, 59, 59).unwrap()
        );
        assert_eq!(at("1970-01-01").seconds, 0);
        assert_eq!(at("1970-01-02T00:00:01").seconds, DAY + 1);
        assert_eq!(at("1969-12-31").seconds, -DAY);
        assert_eq!(at("2000-03-01").seconds, 11_017 * DAY);
    }

    #[test]
    fn dates_that_do_not_exist_are_refused() {
        for text in [
            "",
            "soon",
            "2027",
            "2027-01",
            "2027-1-31",
            "27-01-31",
            "2027-01-31T",
            "2027-01-31T9:30",
            "2027-01-31T09",
            "2027-01-31T09:30:15:00",
            "2027-01-31T24:00",
            "2027-01-31T09:60",
            "2027-01-31T09:30:60",
            "2027-00-10",
            "2027-13-01",
            "2027-01-00",
            "2027-01-32",
            "2027-04-31",
            "2027-02-29",
            "2100-02-29",
            "0000-01-01",
            "2027-01-31Z",
            "2027-01-31T09:30+01:00",
            "2027-01-31T09:30Z",
            " 2027-01-31",
            "2027-01-31 ",
            "+027-01-31",
            "2027/01/31",
            "31-01-2027",
            "2027-01-31T-9:30",
            "\u{662}\u{660}\u{662}\u{667}-01-31",
        ] {
            assert_eq!(Moment::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn leap_days_exist_in_leap_years() {
        assert!(Moment::parse("2024-02-29").is_some());
        assert!(Moment::parse("2028-02-29").is_some());
        assert!(Moment::parse("2000-02-29").is_some());
        assert_eq!(at("2024-03-01").seconds - at("2024-02-28").seconds, 2 * DAY);
        assert_eq!(at("2027-03-01").seconds - at("2027-02-28").seconds, DAY);
        assert_eq!(
            at("2028-01-01").seconds - at("2027-01-01").seconds,
            365 * DAY
        );
        assert_eq!(
            at("2029-01-01").seconds - at("2028-01-01").seconds,
            366 * DAY
        );
    }

    #[test]
    fn moments_are_in_order() {
        assert!(at("2026-12-31T23:59:59") < at("2027-01-01"));
        assert!(at("2027-01-01T00:00:01") > at("2027-01-01"));
        assert!(at("0001-01-01") < at("9999-12-31T23:59:59"));
    }

    #[test]
    fn the_time_left_is_split_into_days_hours_minutes_and_seconds() {
        let value = left("2027-01-01", "2026-12-29T14:20:15");
        assert_eq!(whole(&value, "days"), 2);
        assert_eq!(whole(&value, "hours"), 9);
        assert_eq!(whole(&value, "minutes"), 39);
        assert_eq!(whole(&value, "seconds"), 45);
        assert_eq!(whole(&value, "total_hours"), 57);
        assert_eq!(whole(&value, "total_minutes"), 57 * 60 + 39);
        assert_eq!(whole(&value, "total_seconds"), (57 * 60 + 39) * 60 + 45);
        assert_eq!(value.lookup("passed"), Some(&Value::Bool(false)));
        assert_eq!(value.lookup("percent"), None);
    }

    #[test]
    fn a_date_that_has_come_counts_as_passed_with_nothing_left() {
        for now in ["2027-01-01", "2027-01-01T00:00:01", "2031-06-15T12:00"] {
            let value = left("2027-01-01", now);
            assert_eq!(value.lookup("passed"), Some(&Value::Bool(true)), "{now}");
            for key in ["days", "hours", "minutes", "seconds", "total_seconds"] {
                assert_eq!(whole(&value, key), 0, "{key} at {now}");
            }
        }
        let value = left("2027-01-01", "2026-12-31T23:59:59");
        assert_eq!(value.lookup("passed"), Some(&Value::Bool(false)));
        assert_eq!(whole(&value, "seconds"), 1);
    }

    #[test]
    fn with_a_start_the_countdown_knows_how_far_along_it_is() {
        let countdown = Countdown {
            to: at("2027-01-11"),
            from: Some(at("2027-01-01")),
        };
        let percent = |now: &str| {
            data(&countdown, at(now))
                .lookup("percent")
                .and_then(Value::as_f64)
        };
        assert_eq!(percent("2026-06-01"), Some(0.0));
        assert_eq!(percent("2027-01-01"), Some(0.0));
        assert_eq!(percent("2027-01-03T12:00"), Some(25.0));
        assert_eq!(percent("2027-01-06"), Some(50.0));
        assert_eq!(percent("2027-01-11"), Some(100.0));
        assert_eq!(percent("2028-01-01"), Some(100.0));
    }

    #[test]
    fn a_start_that_is_not_before_the_end_gives_no_percentage() {
        let countdown = Countdown {
            to: at("2027-01-01"),
            from: Some(at("2027-01-01")),
        };
        assert_eq!(data(&countdown, at("2026-12-01")).lookup("percent"), None);
    }

    #[test]
    fn the_far_ends_of_the_calendar_do_not_overflow() {
        let value = left("9999-12-31T23:59:59", "0001-01-01");
        assert_eq!(whole(&value, "days"), 3_652_058);
        assert_eq!(whole(&value, "hours"), 23);
        let value = left("0001-01-01", "9999-12-31T23:59:59");
        assert_eq!(whole(&value, "days"), 0);
    }
}
