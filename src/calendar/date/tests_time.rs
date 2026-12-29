use std::time::{Duration, UNIX_EPOCH};

use super::*;

fn at(year: i32, month: u8, day: u8, hour: u8, minute: u8) -> DateTime {
    Date::new(year, month, day)
        .unwrap()
        .at(Time::new(hour, minute, 0).unwrap())
}

#[test]
fn rejects_times_a_clock_cannot_show() {
    assert!(Time::new(23, 59, 59).is_some());
    assert!(Time::new(24, 0, 0).is_none());
    assert!(Time::new(0, 60, 0).is_none());
    assert!(Time::new(0, 0, 60).is_none());
}

#[test]
fn times_convert_to_seconds_and_back() {
    let time = Time::new(14, 30, 15).unwrap();
    assert_eq!(time.seconds_from_midnight(), 52_215);
    assert_eq!(Time::from_seconds_from_midnight(52_215), time);
    assert_eq!(Time::from_seconds_from_midnight(0), Time::MIDNIGHT);
    assert_eq!(Time::from_seconds_from_midnight(86_400), Time::MIDNIGHT);
    assert_eq!(
        Time::from_seconds_from_midnight(86_399),
        Time::new(23, 59, 59).unwrap()
    );
    assert_eq!((time.hour(), time.minute(), time.second()), (14, 30, 15));
}

#[test]
fn times_and_date_times_sort_chronologically() {
    assert!(Time::new(9, 0, 0) < Time::new(9, 0, 1));
    assert!(Time::new(9, 59, 59) < Time::new(10, 0, 0));
    assert!(at(2024, 1, 31, 23, 59) < at(2024, 2, 1, 0, 0));
    assert!(at(2023, 12, 31, 23, 59) < at(2024, 1, 1, 0, 0));
}

#[test]
fn spans_have_the_usual_units() {
    assert_eq!(Span::minutes(2).as_seconds(), 120);
    assert_eq!(Span::hours(2).as_seconds(), 7_200);
    assert_eq!(Span::days(2).as_seconds(), 172_800);
    assert_eq!(Span::weeks(1), Span::days(7));
    assert_eq!(Span::hours(1) + Span::minutes(30), Span::seconds(5_400));
    assert_eq!(Span::hours(1) - Span::minutes(90), Span::minutes(-30));
    assert_eq!(-Span::minutes(15), Span::seconds(-900));
    assert!(Span::minutes(-1).is_negative());
    assert!(!Span::ZERO.is_negative());
    assert_eq!(Span::default(), Span::ZERO);
}

#[test]
fn span_arithmetic_never_overflows() {
    let huge = Span::seconds(i64::MAX);
    assert_eq!(huge + huge, huge);
    assert_eq!(Span::days(i64::MAX), huge);
    assert_eq!(Span::weeks(i64::MIN), Span::seconds(i64::MIN));
    assert_eq!(-Span::seconds(i64::MIN), huge);
}

#[test]
fn clock_arithmetic_crosses_days() {
    let evening = at(2024, 2, 28, 23, 30);
    assert_eq!(evening.plus(Span::hours(1)), at(2024, 2, 29, 0, 30));
    assert_eq!(evening.plus(Span::days(2)), at(2024, 3, 1, 23, 30));
    assert_eq!(evening.plus(Span::minutes(-1_411)), at(2024, 2, 27, 23, 59));
    assert_eq!(at(2024, 3, 1, 0, 0).since(evening), Span::minutes(1_470));
    assert_eq!(evening.since(at(2024, 3, 1, 0, 0)), Span::minutes(-1_470));
}

#[test]
fn clock_arithmetic_stops_at_the_supported_range() {
    assert_eq!(DateTime::MAX.plus(Span::seconds(1)), DateTime::MAX);
    assert_eq!(DateTime::MIN.plus(Span::seconds(-1)), DateTime::MIN);
    assert_eq!(DateTime::MIN.plus(Span::seconds(i64::MAX)), DateTime::MAX);
    assert_eq!(DateTime::MAX.plus(Span::seconds(i64::MIN)), DateTime::MIN);
    assert_eq!(
        DateTime::MAX.plus(Span::seconds(-1)).time(),
        Time::new(23, 59, 58).unwrap()
    );
}

#[test]
fn timestamps_convert_to_utc_and_back() {
    let epoch = Timestamp::from_unix_seconds(0);
    assert_eq!(epoch.utc(), at(1970, 1, 1, 0, 0));
    assert_eq!(Timestamp::from_unix_seconds(-1).utc().date(), {
        Date::new(1969, 12, 31).unwrap()
    });
    // 2024-03-31 01:00 UTC, the moment Brussels moved its clocks forward.
    let spring = Timestamp::from_unix_seconds(1_711_846_800);
    assert_eq!(spring.utc(), at(2024, 3, 31, 1, 0));
    assert_eq!(Timestamp::from_utc(at(2024, 3, 31, 1, 0)), spring);
    assert_eq!(spring.plus(Span::hours(-1)).utc(), at(2024, 3, 31, 0, 0));
    assert_eq!(spring.since(epoch), Span::seconds(1_711_846_800));
}

#[test]
fn timestamps_outside_the_supported_years_stop_at_the_edge() {
    assert_eq!(Timestamp::from_unix_seconds(i64::MAX).utc(), DateTime::MAX);
    assert_eq!(Timestamp::from_unix_seconds(i64::MIN).utc(), DateTime::MIN);
    let far = Timestamp::from_unix_seconds(i64::MAX);
    assert_eq!(far.plus(Span::seconds(1)), far);
    assert_eq!(
        far.since(Timestamp::from_unix_seconds(i64::MIN)),
        Span::seconds(i64::MAX)
    );
}

#[test]
fn system_time_readings_round_down_to_whole_seconds() {
    let after = UNIX_EPOCH + Duration::from_millis(1_500);
    assert_eq!(Timestamp::from_system_time(after).unix_seconds(), 1);
    let before = UNIX_EPOCH - Duration::from_millis(1_500);
    assert_eq!(Timestamp::from_system_time(before).unix_seconds(), -2);
    let whole = UNIX_EPOCH - Duration::from_secs(2);
    assert_eq!(Timestamp::from_system_time(whole).unix_seconds(), -2);
    assert_eq!(Timestamp::from_system_time(UNIX_EPOCH).unix_seconds(), 0);
}
