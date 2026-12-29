//! Shared helpers for the calendar tests: short constructors and two real
//! zones with daylight saving, one on each side of the Atlantic.

use super::date::{Date, DateTime, Time, Timestamp, Weekday};
use super::zone::{DayRule, NamedZones, Observance, Repeat, RuleZone, UtcOffset};

pub const BRUSSELS: &str = "Europe/Brussels";
pub const NEW_YORK: &str = "America/New_York";

pub fn date(year: i32, month: u8, day: u8) -> Date {
    Date::new(year, month, day).unwrap()
}

pub fn time(hour: u8, minute: u8) -> Time {
    Time::new(hour, minute, 0).unwrap()
}

/// A clock reading.
pub fn at(year: i32, month: u8, day: u8, hour: u8, minute: u8) -> DateTime {
    date(year, month, day).at(time(hour, minute))
}

/// An instant, given as the reading of a clock set to UTC.
pub fn utc(year: i32, month: u8, day: u8, hour: u8, minute: u8) -> Timestamp {
    Timestamp::from_utc(at(year, month, day, hour, minute))
}

pub fn hours(hours: i32) -> UtcOffset {
    UtcOffset::from_seconds(hours * 3_600).unwrap()
}

fn yearly(first: DateTime, from: i32, to: i32, month: u8, day: DayRule) -> Observance {
    Observance {
        first,
        from: hours(from),
        to: hours(to),
        repeat: Repeat::Yearly {
            month,
            day,
            until: None,
        },
    }
}

/// Central European time as observed since 1996: forward on the last Sunday
/// of March at 02:00, back on the last Sunday of October at 03:00.
pub fn brussels() -> RuleZone {
    let last_sunday = DayRule::Nth(-1, Weekday::Sunday);
    RuleZone::new(vec![
        yearly(at(1996, 3, 31, 2, 0), 1, 2, 3, last_sunday),
        yearly(at(1996, 10, 27, 3, 0), 2, 1, 10, last_sunday),
    ])
    .unwrap()
}

/// US Eastern time as observed since 2007: forward on the second Sunday of
/// March at 02:00, back on the first Sunday of November at 02:00.
pub fn new_york() -> RuleZone {
    RuleZone::new(vec![
        yearly(
            at(2007, 3, 11, 2, 0),
            -5,
            -4,
            3,
            DayRule::Nth(2, Weekday::Sunday),
        ),
        yearly(
            at(2007, 11, 4, 2, 0),
            -4,
            -5,
            11,
            DayRule::Nth(1, Weekday::Sunday),
        ),
    ])
    .unwrap()
}

/// Both zones under their IANA names.
pub fn zones() -> NamedZones {
    let mut zones = NamedZones::new();
    zones.insert(BRUSSELS.to_owned(), brussels());
    zones.insert(NEW_YORK.to_owned(), new_york());
    zones
}

/// Days written as `2024-02-29`, to keep long lists of expected dates short.
pub fn days(moments: &[DateTime]) -> Vec<String> {
    moments
        .iter()
        .map(|moment| {
            let day = moment.date();
            format!("{:04}-{:02}-{:02}", day.year(), day.month(), day.day())
        })
        .collect()
}
