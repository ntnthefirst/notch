use super::*;

fn date(year: i32, month: u8, day: u8) -> Date {
    Date::new(year, month, day).unwrap()
}

#[test]
fn rejects_days_the_calendar_does_not_have() {
    assert!(Date::new(2024, 2, 29).is_some());
    assert!(Date::new(2023, 2, 29).is_none());
    assert!(Date::new(2024, 4, 31).is_none());
    assert!(Date::new(2024, 0, 1).is_none());
    assert!(Date::new(2024, 13, 1).is_none());
    assert!(Date::new(2024, 1, 0).is_none());
    assert!(Date::new(0, 1, 1).is_none());
    assert!(Date::new(10_000, 1, 1).is_none());
}

#[test]
fn leap_years_follow_the_gregorian_rule() {
    assert!(is_leap_year(2024));
    assert!(is_leap_year(2000));
    assert!(!is_leap_year(1900));
    assert!(!is_leap_year(2100));
    assert!(!is_leap_year(2023));
    assert_eq!(date(1900, 2, 1).days_in_month(), 28);
    assert_eq!(date(2000, 2, 1).days_in_month(), 29);
    assert_eq!(date(2024, 12, 5).days_in_month(), 31);
    assert_eq!(date(2024, 11, 5).days_in_month(), 30);
}

#[test]
fn day_numbers_match_known_days() {
    assert_eq!(date(1970, 1, 1).day_number(), 0);
    assert_eq!(date(1969, 12, 31).day_number(), -1);
    assert_eq!(date(2000, 3, 1).day_number(), 11_017);
    assert_eq!(date(1900, 1, 1).day_number(), -25_567);
    assert_eq!(date(2200, 12, 31).day_number(), 84_370);
    assert_eq!(Date::MIN.day_number(), -719_162);
    assert_eq!(Date::MAX.day_number(), 2_932_896);
}

#[test]
fn every_supported_day_round_trips_in_order() {
    let mut previous = Date::MIN;
    assert_eq!(Date::from_day_number(previous.day_number()), Some(previous));
    for number in Date::MIN.day_number() + 1..=Date::MAX.day_number() {
        let day = Date::from_day_number(number).unwrap();
        assert_eq!(day.day_number(), number);
        // Each day is the calendar successor of the one before.
        let same_month = day.year() == previous.year() && day.month() == previous.month();
        if same_month {
            assert_eq!(day.day(), previous.day() + 1);
        } else {
            assert_eq!(day.day(), 1);
            assert_eq!(previous.day(), previous.days_in_month());
            assert_eq!(day.months_since(previous), 1);
        }
        assert!(day > previous);
        previous = day;
    }
    assert_eq!(previous, Date::MAX);
}

#[test]
fn day_numbers_outside_the_supported_years_are_refused() {
    assert_eq!(Date::from_day_number(Date::MIN.day_number() - 1), None);
    assert_eq!(Date::from_day_number(Date::MAX.day_number() + 1), None);
    assert_eq!(Date::from_day_number(i64::MIN), None);
    assert_eq!(Date::from_day_number(i64::MAX), None);
}

#[test]
fn weekdays_match_known_days() {
    assert_eq!(date(1970, 1, 1).weekday(), Weekday::Thursday);
    assert_eq!(date(1900, 1, 1).weekday(), Weekday::Monday);
    assert_eq!(date(2000, 1, 1).weekday(), Weekday::Saturday);
    assert_eq!(date(2024, 2, 29).weekday(), Weekday::Thursday);
    assert_eq!(date(2026, 12, 29).weekday(), Weekday::Tuesday);
    assert_eq!(Date::MIN.weekday(), Weekday::Monday);
    assert_eq!(Date::MAX.weekday(), Weekday::Friday);
}

#[test]
fn adding_days_crosses_months_years_and_leap_days() {
    assert_eq!(date(2024, 2, 28).add_days(1), date(2024, 2, 29));
    assert_eq!(date(2024, 2, 28).add_days(2), date(2024, 3, 1));
    assert_eq!(date(2023, 12, 31).add_days(1), date(2024, 1, 1));
    assert_eq!(date(2024, 1, 1).add_days(-1), date(2023, 12, 31));
    assert_eq!(date(2024, 1, 1).add_days(366), date(2025, 1, 1));
    assert_eq!(date(2025, 1, 1).days_since(date(2024, 1, 1)), 366);
    assert_eq!(date(2024, 1, 1).days_since(date(2025, 1, 1)), -366);
}

#[test]
fn arithmetic_stops_at_the_supported_range() {
    assert_eq!(Date::MAX.add_days(1), Date::MAX);
    assert_eq!(Date::MIN.add_days(-1), Date::MIN);
    assert_eq!(date(2024, 1, 1).add_days(i64::MAX), Date::MAX);
    assert_eq!(date(2024, 1, 1).add_days(i64::MIN), Date::MIN);
    assert_eq!(date(9999, 12, 15).add_months(1), Date::MAX);
    assert_eq!(date(1, 1, 15).add_months(-1), Date::MIN);
    assert_eq!(date(2024, 1, 1).add_years(i32::MAX), Date::MAX);
    assert_eq!(date(2024, 1, 1).add_years(i32::MIN), Date::MIN);
}

#[test]
fn adding_months_keeps_the_day_or_takes_the_last_one() {
    assert_eq!(date(2024, 1, 15).add_months(1), date(2024, 2, 15));
    assert_eq!(date(2024, 1, 31).add_months(1), date(2024, 2, 29));
    assert_eq!(date(2023, 1, 31).add_months(1), date(2023, 2, 28));
    assert_eq!(date(2024, 3, 31).add_months(1), date(2024, 4, 30));
    assert_eq!(date(2024, 3, 31).add_months(-1), date(2024, 2, 29));
    assert_eq!(date(2024, 11, 30).add_months(3), date(2025, 2, 28));
    assert_eq!(date(2024, 1, 31).add_months(12), date(2025, 1, 31));
    assert_eq!(date(2024, 1, 31).add_months(-14), date(2022, 11, 30));
    assert_eq!(date(2024, 5, 31).add_months(0), date(2024, 5, 31));
}

#[test]
fn adding_years_moves_a_leap_day_to_the_28th() {
    assert_eq!(date(2024, 2, 29).add_years(1), date(2025, 2, 28));
    assert_eq!(date(2024, 2, 29).add_years(4), date(2028, 2, 29));
    assert_eq!(date(2024, 2, 29).add_years(-24), date(2000, 2, 29));
    assert_eq!(date(2024, 2, 29).add_years(76), date(2100, 2, 28));
    assert_eq!(date(2024, 7, 4).add_years(-1), date(2023, 7, 4));
}

#[test]
fn month_helpers_stay_inside_the_month() {
    let day = date(2024, 2, 14);
    assert_eq!(day.first_of_month(), date(2024, 2, 1));
    assert_eq!(day.last_of_month(), date(2024, 2, 29));
    assert_eq!(day.with_day(29), Some(date(2024, 2, 29)));
    assert_eq!(day.with_day(30), None);
}

#[test]
fn months_between_days_ignore_the_day_of_the_month() {
    assert_eq!(date(2024, 2, 1).months_since(date(2024, 1, 31)), 1);
    assert_eq!(date(2024, 1, 31).months_since(date(2024, 2, 1)), -1);
    assert_eq!(date(2024, 2, 29).months_since(date(2024, 2, 1)), 0);
    assert_eq!(date(2025, 1, 1).months_since(date(2023, 11, 30)), 14);
    assert_eq!(Date::MAX.months_since(Date::MIN), 9999 * 12 - 1);
}

#[test]
fn day_of_year_counts_from_one() {
    assert_eq!(date(2024, 1, 1).day_of_year(), 1);
    assert_eq!(date(2024, 3, 1).day_of_year(), 61);
    assert_eq!(date(2023, 3, 1).day_of_year(), 60);
    assert_eq!(date(2024, 12, 31).day_of_year(), 366);
    assert_eq!(date(2023, 12, 31).day_of_year(), 365);
}

#[test]
fn a_week_starts_on_monday() {
    assert_eq!(date(2024, 5, 15).week_start(), date(2024, 5, 13));
    assert_eq!(date(2024, 5, 13).week_start(), date(2024, 5, 13));
    // Sunday closes the week that began six days earlier.
    assert_eq!(date(2024, 5, 19).week_start(), date(2024, 5, 13));
    assert_eq!(date(2024, 5, 20).week_start(), date(2024, 5, 20));
    assert_eq!(date(2024, 3, 2).week_start(), date(2024, 2, 26));
    assert_eq!(date(2024, 5, 19).week_start().weekday(), Weekday::Monday);
}

#[test]
fn weekdays_count_from_monday() {
    assert_eq!(Weekday::ALL[0], Weekday::Monday);
    assert_eq!(Weekday::ALL[6], Weekday::Sunday);
    for (index, weekday) in Weekday::ALL.into_iter().enumerate() {
        assert_eq!(usize::from(weekday.days_from_monday()), index);
        assert_eq!(Weekday::from_days_from_monday(index as u8), weekday);
        assert_eq!(Weekday::from_days_from_monday(index as u8 + 7), weekday);
    }
    assert_eq!(Weekday::Sunday.days_since(Weekday::Monday), 6);
    assert_eq!(Weekday::Monday.days_since(Weekday::Sunday), 1);
    assert_eq!(Weekday::Friday.days_since(Weekday::Friday), 0);
    assert!(Weekday::Saturday.is_weekend());
    assert!(Weekday::Sunday.is_weekend());
    assert!(!Weekday::Friday.is_weekend());
}

#[test]
fn iso_weeks_belong_to_the_year_of_their_thursday() {
    let week = |year, month, day| {
        let week = date(year, month, day).iso_week();
        (week.year, week.week)
    };
    assert_eq!(week(2024, 1, 1), (2024, 1));
    assert_eq!(week(2021, 1, 1), (2020, 53));
    assert_eq!(week(2021, 1, 3), (2020, 53));
    assert_eq!(week(2021, 1, 4), (2021, 1));
    assert_eq!(week(2023, 1, 1), (2022, 52));
    assert_eq!(week(2010, 1, 3), (2009, 53));
    assert_eq!(week(2019, 12, 30), (2020, 1));
    assert_eq!(week(2024, 12, 29), (2024, 52));
    assert_eq!(week(2024, 12, 30), (2025, 1));
    assert_eq!(week(2026, 12, 31), (2026, 53));
    assert_eq!(week(1, 1, 1), (1, 1));
    assert_eq!(week(9999, 12, 31), (9999, 52));
}

#[test]
fn iso_weeks_convert_back_to_days() {
    let week = |year, week| IsoWeek { year, week };
    assert_eq!(
        Date::from_iso_week(week(2020, 53), Weekday::Friday),
        Some(date(2021, 1, 1))
    );
    assert_eq!(
        Date::from_iso_week(week(2025, 1), Weekday::Monday),
        Some(date(2024, 12, 30))
    );
    assert_eq!(Date::from_iso_week(week(2024, 53), Weekday::Monday), None);
    assert_eq!(Date::from_iso_week(week(2024, 0), Weekday::Monday), None);
    assert_eq!(Date::from_iso_week(week(10_000, 1), Weekday::Monday), None);
    // The last ISO week of the supported range ends after the last day.
    assert_eq!(Date::from_iso_week(week(9999, 52), Weekday::Sunday), None);

    let mut day = date(2019, 12, 1);
    while day < date(2027, 2, 1) {
        assert_eq!(
            Date::from_iso_week(day.iso_week(), day.weekday()),
            Some(day)
        );
        day = day.add_days(1);
    }
}

#[test]
fn finds_the_nth_weekday_of_a_month() {
    let nth = |year, month, weekday, nth| Date::nth_weekday_of_month(year, month, weekday, nth);
    assert_eq!(nth(2024, 2, Weekday::Thursday, 1), Some(date(2024, 2, 1)));
    assert_eq!(nth(2024, 2, Weekday::Thursday, 5), Some(date(2024, 2, 29)));
    assert_eq!(nth(2024, 2, Weekday::Friday, 5), None);
    assert_eq!(nth(2024, 2, Weekday::Friday, -1), Some(date(2024, 2, 23)));
    assert_eq!(nth(2024, 2, Weekday::Thursday, -1), Some(date(2024, 2, 29)));
    assert_eq!(nth(2024, 2, Weekday::Thursday, -5), Some(date(2024, 2, 1)));
    assert_eq!(nth(2024, 2, Weekday::Friday, -5), None);
    assert_eq!(nth(2024, 3, Weekday::Sunday, -1), Some(date(2024, 3, 31)));
    assert_eq!(nth(2024, 10, Weekday::Sunday, -1), Some(date(2024, 10, 27)));
    assert_eq!(nth(2024, 3, Weekday::Sunday, 2), Some(date(2024, 3, 10)));
    assert_eq!(nth(2024, 3, Weekday::Sunday, 0), None);
    assert_eq!(nth(2024, 13, Weekday::Sunday, 1), None);
}
