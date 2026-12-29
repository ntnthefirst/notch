use super::*;
use crate::calendar::date::Weekday;
use crate::calendar::testing::{at, brussels, date, hours, new_york, time, utc};

fn observance(first: DateTime, from: i32, to: i32, repeat: Repeat) -> Observance {
    Observance {
        first,
        from: hours(from),
        to: hours(to),
        repeat,
    }
}

fn yearly(month: u8, day: DayRule, until: Option<Timestamp>) -> Repeat {
    Repeat::Yearly { month, day, until }
}

/// US Eastern time with the rules from before 2007 and those since.
fn new_york_with_history() -> RuleZone {
    let first_sunday = DayRule::Nth(1, Weekday::Sunday);
    let last_sunday = DayRule::Nth(-1, Weekday::Sunday);
    RuleZone::new(vec![
        observance(
            at(1987, 4, 5, 2, 0),
            -5,
            -4,
            yearly(4, first_sunday, Some(utc(2006, 4, 2, 7, 0))),
        ),
        observance(
            at(1967, 10, 29, 2, 0),
            -4,
            -5,
            yearly(10, last_sunday, Some(utc(2006, 10, 29, 6, 0))),
        ),
        observance(
            at(2007, 3, 11, 2, 0),
            -5,
            -4,
            yearly(3, DayRule::Nth(2, Weekday::Sunday), None),
        ),
        observance(
            at(2007, 11, 4, 2, 0),
            -4,
            -5,
            yearly(11, first_sunday, None),
        ),
    ])
    .unwrap()
}

#[test]
fn day_rules_pick_a_day_of_the_month() {
    assert_eq!(
        DayRule::MonthDay(15).in_month(2024, 2),
        Some(date(2024, 2, 15))
    );
    assert_eq!(
        DayRule::MonthDay(-1).in_month(2024, 2),
        Some(date(2024, 2, 29))
    );
    assert_eq!(
        DayRule::MonthDay(-1).in_month(2023, 2),
        Some(date(2023, 2, 28))
    );
    assert_eq!(
        DayRule::MonthDay(-29).in_month(2024, 2),
        Some(date(2024, 2, 1))
    );
    assert_eq!(DayRule::MonthDay(30).in_month(2024, 2), None);
    assert_eq!(DayRule::MonthDay(-30).in_month(2024, 2), None);
    assert_eq!(DayRule::MonthDay(0).in_month(2024, 2), None);
    assert_eq!(DayRule::MonthDay(i8::MIN).in_month(2024, 1), None);
    assert_eq!(
        DayRule::Nth(-1, Weekday::Sunday).in_month(2024, 10),
        Some(date(2024, 10, 27))
    );
    assert_eq!(DayRule::Nth(1, Weekday::Sunday).in_month(2024, 13), None);
}

#[test]
fn on_or_after_finds_the_first_such_weekday() {
    // "Sunday on or after the 8th" is the second Sunday.
    let rule = DayRule::OnOrAfter(8, Weekday::Sunday);
    assert_eq!(rule.in_month(2024, 3), Some(date(2024, 3, 10)));
    assert_eq!(rule.in_month(2026, 3), Some(date(2026, 3, 8)));
    assert_eq!(
        DayRule::OnOrAfter(1, Weekday::Friday).in_month(2024, 3),
        Some(date(2024, 3, 1))
    );
    // Past the end of the month it names no day.
    assert_eq!(
        DayRule::OnOrAfter(30, Weekday::Monday).in_month(2024, 6),
        None
    );
    assert_eq!(
        DayRule::OnOrAfter(31, Weekday::Monday).in_month(2024, 6),
        None
    );
    assert_eq!(
        DayRule::OnOrAfter(0, Weekday::Monday).in_month(2024, 6),
        None
    );
    assert_eq!(
        DayRule::OnOrAfter(u8::MAX, Weekday::Monday).in_month(2024, 6),
        None
    );
}

#[test]
fn a_zone_needs_at_least_one_observance() {
    assert_eq!(RuleZone::new(Vec::new()), None);
}

#[test]
fn before_the_first_onset_the_zone_runs_on_its_starting_offset() {
    assert_eq!(brussels().offset_at(utc(1970, 1, 1, 0, 0)), hours(1));
    assert_eq!(new_york().offset_at(utc(1970, 1, 1, 0, 0)), hours(-5));
    assert_eq!(new_york().offset_at(utc(2007, 3, 11, 6, 59)), hours(-5));
    assert_eq!(new_york().offset_at(utc(2007, 3, 11, 7, 0)), hours(-4));
}

#[test]
fn a_single_change_holds_for_ever() {
    let zone = RuleZone::new(vec![observance(at(2020, 6, 1, 0, 0), 3, 4, Repeat::Once)]).unwrap();
    assert_eq!(zone.offset_at(utc(2020, 5, 31, 20, 59)), hours(3));
    assert_eq!(zone.offset_at(utc(2020, 5, 31, 21, 0)), hours(4));
    assert_eq!(zone.offset_at(utc(2090, 1, 1, 0, 0)), hours(4));
}

#[test]
fn rules_with_an_end_stop_at_it() {
    let zone = new_york_with_history();
    // The old rules: first Sunday of April, last Sunday of October.
    assert_eq!(zone.offset_at(utc(2006, 4, 2, 6, 59)), hours(-5));
    assert_eq!(zone.offset_at(utc(2006, 4, 2, 7, 0)), hours(-4));
    assert_eq!(zone.offset_at(utc(2006, 10, 29, 5, 59)), hours(-4));
    assert_eq!(zone.offset_at(utc(2006, 10, 29, 6, 0)), hours(-5));
    // From 2007 the clocks go forward three weeks earlier and the old
    // April rule no longer applies.
    assert_eq!(zone.offset_at(utc(2007, 3, 11, 7, 0)), hours(-4));
    assert_eq!(zone.offset_at(utc(2007, 4, 1, 12, 0)), hours(-4));
    // The old October rule would have gone back a week before the new one.
    assert_eq!(zone.offset_at(utc(2007, 10, 28, 12, 0)), hours(-4));
    assert_eq!(zone.offset_at(utc(2007, 11, 4, 6, 0)), hours(-5));
    assert_eq!(zone.offset_at(utc(2024, 7, 1, 0, 0)), hours(-4));
    assert_eq!(zone.offset_at(utc(1990, 7, 1, 0, 0)), hours(-4));
    assert_eq!(zone.offset_at(utc(1990, 1, 1, 0, 0)), hours(-5));
}

#[test]
fn listed_onsets_apply_from_each_listed_reading() {
    let zone = RuleZone::new(vec![
        observance(
            at(2020, 3, 1, 2, 0),
            0,
            1,
            Repeat::Dates(vec![at(2022, 3, 6, 2, 0), at(2021, 3, 7, 2, 0)]),
        ),
        observance(
            at(2020, 10, 4, 3, 0),
            1,
            0,
            Repeat::Dates(vec![at(2021, 10, 3, 3, 0)]),
        ),
    ])
    .unwrap();
    assert_eq!(zone.offset_at(utc(2020, 3, 1, 1, 59)), hours(0));
    assert_eq!(zone.offset_at(utc(2020, 3, 1, 2, 0)), hours(1));
    assert_eq!(zone.offset_at(utc(2020, 12, 1, 0, 0)), hours(0));
    assert_eq!(zone.offset_at(utc(2021, 3, 7, 2, 0)), hours(1));
    assert_eq!(zone.offset_at(utc(2021, 10, 3, 2, 0)), hours(0));
    // The last listed change stays in force.
    assert_eq!(zone.offset_at(utc(2022, 3, 6, 2, 0)), hours(1));
    assert_eq!(zone.offset_at(utc(2030, 1, 1, 0, 0)), hours(1));
}

#[test]
fn a_rule_for_a_day_some_years_lack_uses_the_latest_year_that_has_it() {
    let leap_day = RuleZone::new(vec![observance(
        at(2016, 2, 29, 0, 0),
        0,
        1,
        yearly(2, DayRule::MonthDay(29), None),
    )])
    .unwrap();
    assert_eq!(leap_day.offset_at(utc(2016, 2, 28, 23, 59)), hours(0));
    assert_eq!(leap_day.offset_at(utc(2023, 6, 1, 0, 0)), hours(1));
}

#[test]
fn named_zones_replace_a_zone_given_twice() {
    let mut zones = NamedZones::new();
    assert!(zones.is_empty());
    zones.insert("Custom".to_owned(), brussels());
    zones.insert("Custom".to_owned(), new_york());
    assert_eq!(zones.len(), 1);
    assert_eq!(zones.get("Custom"), Some(&new_york()));
    assert_eq!(zones.get("Other"), None);
}

#[test]
fn a_year_without_daylight_time_keeps_one_offset() {
    let year = YearOffsets {
        standard: hours(3),
        daylight: None,
    };
    assert_eq!(year.offset_at(utc(2024, 7, 1, 0, 0)), hours(3));
}

fn brussels_year(year: i32) -> YearOffsets {
    let last_sunday = |month| {
        DayRule::Nth(-1, Weekday::Sunday)
            .in_month(year, month)
            .unwrap()
    };
    YearOffsets {
        standard: hours(1),
        daylight: Some(DaylightPeriod {
            offset: hours(2),
            begins: last_sunday(3).at(time(2, 0)),
            ends: last_sunday(10).at(time(3, 0)),
        }),
    }
}

fn sydney_year(year: i32) -> YearOffsets {
    let first_sunday = |month| {
        DayRule::Nth(1, Weekday::Sunday)
            .in_month(year, month)
            .unwrap()
    };
    YearOffsets {
        standard: hours(10),
        daylight: Some(DaylightPeriod {
            offset: hours(11),
            begins: first_sunday(10).at(time(2, 0)),
            ends: first_sunday(4).at(time(3, 0)),
        }),
    }
}

#[test]
fn a_northern_year_has_daylight_time_in_the_middle() {
    let year = brussels_year(2024);
    assert_eq!(year.offset_at(utc(2024, 1, 1, 0, 0)), hours(1));
    assert_eq!(year.offset_at(utc(2024, 3, 31, 0, 59)), hours(1));
    assert_eq!(year.offset_at(utc(2024, 3, 31, 1, 0)), hours(2));
    assert_eq!(year.offset_at(utc(2024, 10, 27, 0, 59)), hours(2));
    assert_eq!(year.offset_at(utc(2024, 10, 27, 1, 0)), hours(1));
    assert_eq!(year.offset_at(utc(2024, 12, 31, 22, 0)), hours(1));
}

#[test]
fn a_southern_year_has_daylight_time_at_both_ends() {
    let year = sydney_year(2024);
    assert_eq!(year.offset_at(utc(2024, 1, 15, 0, 0)), hours(11));
    assert_eq!(year.offset_at(utc(2024, 4, 6, 15, 59)), hours(11));
    assert_eq!(year.offset_at(utc(2024, 4, 6, 16, 0)), hours(10));
    assert_eq!(year.offset_at(utc(2024, 10, 5, 15, 59)), hours(10));
    assert_eq!(year.offset_at(utc(2024, 10, 5, 16, 0)), hours(11));
}

#[test]
fn yearly_data_is_looked_up_by_the_local_year() {
    let asked = std::cell::RefCell::new(Vec::new());
    let lookup = |year| {
        asked.borrow_mut().push(year);
        Some(sydney_year(year))
    };
    // 20:00 UTC on New Year's Eve is already 1 January in Sydney.
    let offset = offset_by_year(utc(2024, 12, 31, 20, 0), lookup);
    assert_eq!(offset, Some(hours(11)));
    assert_eq!(*asked.borrow(), [2024, 2025]);

    assert_eq!(
        offset_by_year(utc(2024, 7, 1, 0, 0), |year| Some(brussels_year(year))),
        Some(hours(2))
    );
    assert_eq!(offset_by_year(utc(2024, 7, 1, 0, 0), |_| None), None);
    // Data for the neighbouring year may be missing; the first answer holds.
    let only_2024 = |year| (year == 2024).then(|| sydney_year(year));
    assert_eq!(
        offset_by_year(utc(2024, 12, 31, 20, 0), only_2024),
        Some(hours(11))
    );
}

#[test]
fn yearly_data_agrees_with_the_rule_zone_all_year() {
    let rules = brussels();
    let mut instant = utc(2023, 12, 30, 0, 0);
    while instant < utc(2025, 1, 3, 0, 0) {
        assert_eq!(
            offset_by_year(instant, |year| Some(brussels_year(year))),
            Some(rules.offset_at(instant)),
            "{:?}",
            instant.utc()
        );
        instant = instant.plus(Span::minutes(30));
    }
}
