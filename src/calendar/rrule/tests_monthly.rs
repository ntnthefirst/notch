//! Monthly rules, checked against the examples of RFC 5545 and the cases
//! calendars get wrong.

use super::*;
use crate::calendar::date::Span;
use crate::calendar::testing::{at, days};

use Frequency::Monthly;
use Weekday::{Friday, Monday, Sunday, Thursday, Tuesday, Wednesday};

const WORKDAYS: [Weekday; 5] = [Monday, Tuesday, Wednesday, Thursday, Friday];

fn make(frequency: Frequency, change: impl FnOnce(&mut Rule)) -> Rule {
    let mut rule = Rule::new(frequency);
    change(&mut rule);
    rule
}

fn every(weekdays: &[Weekday]) -> Vec<WeekdayNum> {
    weekdays.iter().copied().map(WeekdayNum::every).collect()
}

/// The first `count` occurrences, looking up to forty years ahead.
fn first(count: usize, rule: &Rule, start: DateTime) -> Vec<String> {
    let found = expand(rule, start, None, start..start.plus(Span::days(14_610)));
    days(&found[..count.min(found.len())])
}

fn all(rule: &Rule, start: DateTime) -> Vec<String> {
    days(&expand(rule, start, None, DateTime::MIN..DateTime::MAX))
}

#[test]
fn monthly_on_the_31st_skips_shorter_months() {
    let monthly = Rule::new(Monthly);
    assert_eq!(
        first(7, &monthly, at(2024, 1, 31, 10, 0)),
        [
            "2024-01-31",
            "2024-03-31",
            "2024-05-31",
            "2024-07-31",
            "2024-08-31",
            "2024-10-31",
            "2024-12-31"
        ]
    );
}

#[test]
fn monthly_on_the_29th_and_30th_follow_february() {
    let monthly = Rule::new(Monthly);
    assert_eq!(
        first(4, &monthly, at(2023, 1, 30, 10, 0)),
        ["2023-01-30", "2023-03-30", "2023-04-30", "2023-05-30"]
    );
    assert_eq!(
        first(3, &monthly, at(2023, 1, 29, 10, 0)),
        ["2023-01-29", "2023-03-29", "2023-04-29"]
    );
    assert_eq!(
        first(3, &monthly, at(2024, 1, 29, 10, 0)),
        ["2024-01-29", "2024-02-29", "2024-03-29"]
    );
}

#[test]
fn the_last_day_of_the_month_is_counted_from_its_end() {
    let last_day = make(Monthly, |rule| rule.by_month_day = vec![-1]);
    assert_eq!(
        first(5, &last_day, at(2024, 1, 31, 10, 0)),
        [
            "2024-01-31",
            "2024-02-29",
            "2024-03-31",
            "2024-04-30",
            "2024-05-31"
        ]
    );
    // First and last day of the month, ten times (RFC 5545).
    let both = make(Monthly, |rule| {
        rule.by_month_day = vec![1, -1];
        rule.end = End::Count(10);
    });
    assert_eq!(
        all(&both, at(1997, 9, 30, 9, 0)),
        [
            "1997-09-30",
            "1997-10-01",
            "1997-10-31",
            "1997-11-01",
            "1997-11-30",
            "1997-12-01",
            "1997-12-31",
            "1998-01-01",
            "1998-01-31",
            "1998-02-01"
        ]
    );
}

#[test]
fn a_day_a_month_lacks_is_skipped_not_moved() {
    // The 15th and the 30th, five times: February has no 30th (RFC 5545).
    let rule = make(Monthly, |rule| {
        rule.by_month_day = vec![15, 30];
        rule.end = End::Count(5);
    });
    assert_eq!(
        all(&rule, at(2007, 1, 15, 9, 0)),
        [
            "2007-01-15",
            "2007-01-30",
            "2007-02-15",
            "2007-03-15",
            "2007-03-30"
        ]
    );
}

#[test]
fn the_last_friday_of_each_month() {
    let last_friday = make(Monthly, |rule| {
        rule.by_day = vec![WeekdayNum::nth(-1, Friday)]
    });
    assert_eq!(
        first(6, &last_friday, at(2024, 1, 26, 16, 0)),
        [
            "2024-01-26",
            "2024-02-23",
            "2024-03-29",
            "2024-04-26",
            "2024-05-31",
            "2024-06-28"
        ]
    );
}

#[test]
fn the_nth_weekday_of_each_month() {
    let second_tuesday = make(Monthly, |rule| {
        rule.by_day = vec![WeekdayNum::nth(2, Tuesday)]
    });
    assert_eq!(
        first(4, &second_tuesday, at(2024, 1, 9, 9, 0)),
        ["2024-01-09", "2024-02-13", "2024-03-12", "2024-04-09"]
    );
    // A fifth Friday exists only in some months.
    let fifth_friday = make(Monthly, |rule| {
        rule.by_day = vec![WeekdayNum::nth(5, Friday)]
    });
    assert_eq!(
        first(4, &fifth_friday, at(2024, 3, 29, 9, 0)),
        ["2024-03-29", "2024-05-31", "2024-08-30", "2024-11-29"]
    );
    // Every other month on the first and last Sunday (RFC 5545).
    let rule = make(Monthly, |rule| {
        rule.interval = 2;
        rule.end = End::Count(10);
        rule.by_day = vec![WeekdayNum::nth(1, Sunday), WeekdayNum::nth(-1, Sunday)];
    });
    assert_eq!(
        all(&rule, at(1997, 9, 7, 9, 0)),
        [
            "1997-09-07",
            "1997-09-28",
            "1997-11-02",
            "1997-11-30",
            "1998-01-04",
            "1998-01-25",
            "1998-03-01",
            "1998-03-29",
            "1998-05-03",
            "1998-05-31"
        ]
    );
}

#[test]
fn positions_pick_from_the_days_of_one_period() {
    let last_workday = make(Monthly, |rule| {
        rule.by_day = every(&WORKDAYS);
        rule.by_set_pos = vec![-1];
    });
    assert_eq!(
        first(6, &last_workday, at(2024, 1, 31, 17, 0)),
        [
            "2024-01-31",
            "2024-02-29",
            "2024-03-29",
            "2024-04-30",
            "2024-05-31",
            "2024-06-28"
        ]
    );
    let first_workday = make(Monthly, |rule| {
        rule.by_day = every(&WORKDAYS);
        rule.by_set_pos = vec![1];
    });
    assert_eq!(
        first(4, &first_workday, at(2024, 6, 3, 9, 0)),
        ["2024-06-03", "2024-07-01", "2024-08-01", "2024-09-02"]
    );
    // The second-to-last weekday of the month (RFC 5545).
    let rule = make(Monthly, |rule| {
        rule.by_day = every(&WORKDAYS);
        rule.by_set_pos = vec![-2];
    });
    assert_eq!(
        first(7, &rule, at(1997, 9, 29, 9, 0)),
        [
            "1997-09-29",
            "1997-10-30",
            "1997-11-27",
            "1997-12-30",
            "1998-01-29",
            "1998-02-26",
            "1998-03-30"
        ]
    );
    // The third Tuesday, Wednesday or Thursday of the month, three times.
    let rule = make(Monthly, |rule| {
        rule.by_day = every(&[Tuesday, Wednesday, Thursday]);
        rule.by_set_pos = vec![3];
        rule.end = End::Count(3);
    });
    assert_eq!(
        all(&rule, at(1997, 9, 4, 9, 0)),
        ["1997-09-04", "1997-10-07", "1997-11-06"]
    );
    // Positions outside the period pick nothing.
    let rule = make(Monthly, |rule| {
        rule.by_day = every(&[Monday]);
        rule.by_set_pos = vec![6, -6, 0];
    });
    assert_eq!(first(3, &rule, at(2024, 1, 1, 9, 0)), ["2024-01-01"]);
}

#[test]
fn every_18_months_on_six_days() {
    // RFC 5545: the 10th to the 15th, every 18 months, ten times.
    let rule = make(Monthly, |rule| {
        rule.interval = 18;
        rule.end = End::Count(10);
        rule.by_month_day = vec![10, 11, 12, 13, 14, 15];
    });
    assert_eq!(
        all(&rule, at(1997, 9, 10, 9, 0)),
        [
            "1997-09-10",
            "1997-09-11",
            "1997-09-12",
            "1997-09-13",
            "1997-09-14",
            "1997-09-15",
            "1999-03-10",
            "1999-03-11",
            "1999-03-12",
            "1999-03-13"
        ]
    );
}
