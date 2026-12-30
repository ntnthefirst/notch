//! The fixed "now" that every sample agrees on.
//!
//! A working Tuesday late in the morning, in the Netherlands. Every sample
//! takes its times from here, so the pages tell one story: the meeting the
//! calendar is about to start is the one the smart layer ranks first, and
//! the note that was edited a minute ago is younger than the song.

use std::time::{Duration, SystemTime};

use crate::calendar::clock::Clock;
use crate::calendar::date::{Date, DateTime, Span, Time, Timestamp, Weekday};
use crate::calendar::entry::{Context, DateOrder};
use crate::calendar::event::{ZoneRef, ZonedTime};
use crate::calendar::zone::{DayRule, NamedZones, Observance, Repeat, RuleZone, UtcOffset};
use crate::widgets::local::countdown;

const SECONDS_PER_HOUR: i32 = 3_600;
const MS_PER_SECOND: u64 = 1_000;
const MS_PER_MINUTE: u64 = 60 * MS_PER_SECOND;
/// Hours the zone is ahead of UTC in winter and in summer.
const WINTER_HOURS: i32 = 1;
const SUMMER_HOURS: i32 = 2;
/// The months in which the clocks go forward and back, on the last Sunday.
const FORWARD_MONTH: u8 = 3;
const BACK_MONTH: u8 = 10;
/// The first year the zone followed today's rule, and when it changed then:
/// forward at two at night, back at three.
const RULE_YEAR: i32 = 1996;
const FIRST_FORWARD: DateTime = date(RULE_YEAR, FORWARD_MONTH, 31).at(time(2, 0));
const FIRST_BACK: DateTime = date(RULE_YEAR, BACK_MONTH, 27).at(time(3, 0));

/// A date that is known to exist when the program is built: a wrong one
/// stops the build, never a run.
const fn date(year: i32, month: u8, day: u8) -> Date {
    match Date::new(year, month, day) {
        Some(date) => date,
        None => panic!("the sample data names a date that does not exist"),
    }
}

/// The same for a time of day.
const fn time(hour: u8, minute: u8) -> Time {
    match Time::new(hour, minute, 0) {
        Some(time) => time,
        None => panic!("the sample data names a time that does not exist"),
    }
}

/// The moment all samples are made for.
pub struct Moment;

impl Moment {
    /// Where the viewer of the samples lives.
    pub const ZONE: &'static str = "Europe/Amsterdam";
    /// Tuesday 10 November 2026: a week inside one month, in winter time.
    pub const DATE: Date = date(2026, 11, 10);
    /// Four minutes before the next meeting, so its Join button shows.
    pub const TIME: Time = time(10, 56);
    /// What the viewer's clock shows.
    pub const LOCAL: DateTime = DateTime::new(Self::DATE, Self::TIME);
    /// The instant itself. In November the zone is one hour ahead of UTC.
    pub const NOW: Timestamp =
        Timestamp::from_utc(Self::LOCAL.plus(Span::hours(-(WINTER_HOURS as i64))));

    /// The moment in milliseconds since 1970, which is also what the
    /// samples pass wherever a model asks for "now" in milliseconds.
    pub const fn unix_ms() -> u64 {
        Self::NOW.unix_seconds().unsigned_abs() * MS_PER_SECOND
    }

    /// This many minutes before the moment, in milliseconds since 1970.
    pub const fn minutes_ago(minutes: u64) -> u64 {
        Self::unix_ms().saturating_sub(minutes * MS_PER_MINUTE)
    }

    /// This many seconds before the moment, in milliseconds since 1970.
    pub const fn seconds_ago(seconds: u64) -> u64 {
        Self::unix_ms().saturating_sub(seconds * MS_PER_SECOND)
    }

    /// The moment, or one this many minutes before it, as the clock of the
    /// system gives it.
    pub fn system_time(minutes_ago: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_millis(Self::minutes_ago(minutes_ago))
    }

    /// The Monday of the week the moment is in.
    pub const fn week_start() -> Date {
        Self::DATE.week_start()
    }

    /// A day of that week.
    pub const fn day(weekday: Weekday) -> Date {
        Self::week_start().add_days(weekday.days_from_monday() as i64)
    }

    /// What the viewer's clock shows at a time on a day of that week. A
    /// time that does not exist is midnight.
    pub fn reading(weekday: Weekday, hour: u8, minute: u8) -> DateTime {
        let time = Time::new(hour, minute, 0).unwrap_or(Time::MIDNIGHT);
        Self::day(weekday).at(time)
    }

    /// The same as the time of an event in the viewer's zone.
    pub fn zoned(weekday: Weekday, hour: u8, minute: u8) -> ZonedTime {
        ZonedTime {
            local: Self::reading(weekday, hour, minute),
            zone: ZoneRef::Named(Self::ZONE.to_owned()),
        }
    }

    /// The zone of the viewer, with its summer time, under its name. The
    /// samples bring their own zone data, so they look the same on a PC
    /// that is set to another zone.
    pub fn zones() -> NamedZones {
        let offset = |hours: i32| {
            UtcOffset::from_seconds(hours * SECONDS_PER_HOUR).unwrap_or(UtcOffset::UTC)
        };
        let (winter, summer) = (offset(WINTER_HOURS), offset(SUMMER_HOURS));
        let yearly = |first: DateTime, month: u8, from: UtcOffset, to: UtcOffset| Observance {
            first,
            from,
            to,
            repeat: Repeat::Yearly {
                month,
                day: DayRule::Nth(-1, Weekday::Sunday),
                until: None,
            },
        };
        let forward = yearly(FIRST_FORWARD, FORWARD_MONTH, winter, summer);
        let back = yearly(FIRST_BACK, BACK_MONTH, summer, winter);
        let mut zones = NamedZones::new();
        if let Some(zone) = RuleZone::new(vec![forward, back]) {
            zones.insert(Self::ZONE.to_owned(), zone);
        }
        zones
    }

    /// The instant at which the viewer's clock shows a reading.
    pub fn instant(local: DateTime) -> Timestamp {
        let zones = Self::zones();
        Clock::new(&zones, Self::ZONE).instant_in(&ZoneRef::Named(Self::ZONE.to_owned()), local)
    }

    /// What a line typed into the calendar is read against.
    pub fn entry_context() -> Context {
        Context {
            now: Self::LOCAL,
            zone: ZoneRef::Named(Self::ZONE.to_owned()),
            order: DateOrder::DayMonthYear,
        }
    }

    /// The moment as a countdown widget counts from it.
    pub fn countdown() -> Option<countdown::Moment> {
        let (date, time) = (Self::DATE, Self::TIME);
        countdown::Moment::new(
            date.year(),
            u32::from(date.month()),
            u32::from(date.day()),
            u32::from(time.hour()),
            u32::from(time.minute()),
            0,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_moment_is_a_tuesday_late_in_the_morning() {
        assert_eq!(Moment::DATE.weekday(), Weekday::Tuesday);
        assert!((10..12).contains(&Moment::TIME.hour()));
        assert_eq!(Moment::week_start().weekday(), Weekday::Monday);
        assert_eq!(Moment::day(Weekday::Tuesday), Moment::DATE);
    }

    #[test]
    fn the_whole_week_lies_in_one_month() {
        let sunday = Moment::day(Weekday::Sunday);
        assert_eq!(Moment::week_start().month(), sunday.month());
    }

    #[test]
    fn the_instant_is_what_the_clock_in_the_zone_shows() {
        let zones = Moment::zones();
        assert_eq!(zones.len(), 1);
        let clock = Clock::new(&zones, Moment::ZONE);
        assert_eq!(clock.local(Moment::NOW), Moment::LOCAL);
        assert_eq!(Moment::instant(Moment::LOCAL), Moment::NOW);
    }

    #[test]
    fn the_zone_keeps_summer_time() {
        let zones = Moment::zones();
        let clock = Clock::new(&zones, Moment::ZONE);
        let noon_utc = |month: u8| Timestamp::from_utc(date(2026, month, 15).at(time(12, 0)));
        assert_eq!(clock.local(noon_utc(7)).time(), time(14, 0));
        assert_eq!(clock.local(noon_utc(1)).time(), time(13, 0));
    }

    #[test]
    fn milliseconds_count_back_from_the_moment() {
        assert_eq!(Moment::unix_ms() % MS_PER_MINUTE, 0);
        assert_eq!(Moment::minutes_ago(0), Moment::unix_ms());
        assert_eq!(
            Moment::unix_ms() - Moment::minutes_ago(2),
            2 * MS_PER_MINUTE
        );
        assert_eq!(Moment::seconds_ago(60), Moment::minutes_ago(1));
        let since_1970 = Moment::system_time(0).duration_since(SystemTime::UNIX_EPOCH);
        assert_eq!(
            since_1970.unwrap().as_millis(),
            u128::from(Moment::unix_ms())
        );
    }

    #[test]
    fn readings_of_the_week_fall_on_their_day() {
        let friday = Moment::reading(Weekday::Friday, 16, 30);
        assert_eq!(friday.date().weekday(), Weekday::Friday);
        assert_eq!(friday.time(), time(16, 30));
        assert_eq!(
            Moment::reading(Weekday::Monday, 99, 0).time(),
            Time::MIDNIGHT
        );
        assert!(Moment::countdown().is_some());
    }
}
