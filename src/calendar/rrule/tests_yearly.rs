//! Yearly, weekly and daily rules, checked against the examples of
//! RFC 5545.

use super::*;
use crate::calendar::date::Span;
use crate::calendar::testing::{at, days};

use Frequency::{Daily, Monthly, Weekly, Yearly};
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
fn weekdays_and_month_days_together_must_both_fit() {
    // Friday the 13th (RFC 5545; the start itself is not one).
    let rule = make(Monthly, |rule| {
        rule.by_day = every(&[Friday]);
        rule.by_month_day = vec![13];
    });
    assert_eq!(
        first(6, &rule, at(1997, 9, 2, 9, 0)),
        [
            "1997-09-02",
            "1998-02-13",
            "1998-03-13",
            "1998-11-13",
            "1999-08-13",
            "2000-10-13"
        ]
    );
    // US election day: the Tuesday after the first Monday of November,
    // every four years (RFC 5545).
    let rule = make(Yearly, |rule| {
        rule.interval = 4;
        rule.by_month = vec![11];
        rule.by_day = every(&[Tuesday]);
        rule.by_month_day = vec![2, 3, 4, 5, 6, 7, 8];
    });
    assert_eq!(
        first(3, &rule, at(1996, 11, 5, 9, 0)),
        ["1996-11-05", "2000-11-07", "2004-11-02"]
    );
}

#[test]
fn a_yearly_leap_day_only_comes_in_leap_years() {
    let yearly = Rule::new(Yearly);
    assert_eq!(
        first(4, &yearly, at(2024, 2, 29, 12, 0)),
        ["2024-02-29", "2028-02-29", "2032-02-29", "2036-02-29"]
    );
    // 2100 is not a leap year.
    let found = expand(
        &yearly,
        at(2024, 2, 29, 12, 0),
        None,
        at(2095, 1, 1, 0, 0)..at(2110, 1, 1, 0, 0),
    );
    assert_eq!(days(&found), ["2096-02-29", "2104-02-29", "2108-02-29"]);
}

#[test]
fn a_yearly_rule_repeats_the_date_of_the_start() {
    let yearly = Rule::new(Yearly);
    assert_eq!(
        first(3, &yearly, at(2023, 7, 4, 12, 0)),
        ["2023-07-04", "2024-07-04", "2025-07-04"]
    );
    // Every other year in January, February and March (RFC 5545).
    let rule = make(Yearly, |rule| {
        rule.interval = 2;
        rule.end = End::Count(10);
        rule.by_month = vec![1, 2, 3];
    });
    assert_eq!(
        all(&rule, at(1997, 3, 10, 9, 0)),
        [
            "1997-03-10",
            "1999-01-10",
            "1999-02-10",
            "1999-03-10",
            "2001-01-10",
            "2001-02-10",
            "2001-03-10",
            "2003-01-10",
            "2003-02-10",
            "2003-03-10"
        ]
    );
}

#[test]
fn yearly_weekdays_count_within_the_month_or_the_year() {
    // The last Sunday of October: when Europe sets its clocks back.
    let rule = make(Yearly, |rule| {
        rule.by_month = vec![10];
        rule.by_day = vec![WeekdayNum::nth(-1, Sunday)];
    });
    assert_eq!(
        first(3, &rule, at(2023, 10, 29, 3, 0)),
        ["2023-10-29", "2024-10-27", "2025-10-26"]
    );
    // Every Thursday in March (RFC 5545).
    let rule = make(Yearly, |rule| {
        rule.by_month = vec![3];
        rule.by_day = every(&[Thursday]);
    });
    assert_eq!(
        first(7, &rule, at(1997, 3, 13, 9, 0)),
        [
            "1997-03-13",
            "1997-03-20",
            "1997-03-27",
            "1998-03-05",
            "1998-03-12",
            "1998-03-19",
            "1998-03-26"
        ]
    );
    // The 20th Monday of the year (RFC 5545).
    let rule = make(Yearly, |rule| {
        rule.by_day = vec![WeekdayNum::nth(20, Monday)]
    });
    assert_eq!(
        first(3, &rule, at(1997, 5, 19, 9, 0)),
        ["1997-05-19", "1998-05-18", "1999-05-17"]
    );
    let last_friday = make(Yearly, |rule| {
        rule.by_day = vec![WeekdayNum::nth(-1, Friday)]
    });
    assert_eq!(
        first(3, &last_friday, at(2023, 12, 29, 9, 0)),
        ["2023-12-29", "2024-12-27", "2025-12-26"]
    );
    // A 54th Monday never comes.
    let never = make(Yearly, |rule| {
        rule.by_day = vec![WeekdayNum::nth(54, Monday)]
    });
    assert_eq!(first(3, &never, at(2024, 1, 1, 9, 0)), ["2024-01-01"]);
}

#[test]
fn yearly_month_days_apply_to_every_month_unless_months_are_given() {
    let rule = make(Yearly, |rule| rule.by_month_day = vec![15]);
    assert_eq!(
        first(3, &rule, at(2024, 1, 15, 9, 0)),
        ["2024-01-15", "2024-02-15", "2024-03-15"]
    );
    let rule = make(Yearly, |rule| {
        rule.by_month = vec![6, 12];
        rule.by_month_day = vec![-1];
    });
    assert_eq!(
        first(3, &rule, at(2024, 6, 30, 9, 0)),
        ["2024-06-30", "2024-12-31", "2025-06-30"]
    );
}

#[test]
fn daily_rules_are_narrowed_by_weekday_month_and_month_day() {
    let workdays = make(Daily, |rule| rule.by_day = every(&WORKDAYS));
    // Starts on a Friday and skips the weekend.
    assert_eq!(
        first(4, &workdays, at(2024, 5, 17, 9, 0)),
        ["2024-05-17", "2024-05-20", "2024-05-21", "2024-05-22"]
    );
    // Every day in January (RFC 5545).
    let january = make(Daily, |rule| rule.by_month = vec![1]);
    let found = expand(
        &january,
        at(1998, 1, 1, 9, 0),
        None,
        at(1998, 1, 30, 0, 0)..at(1999, 1, 3, 0, 0),
    );
    assert_eq!(
        days(&found),
        ["1998-01-30", "1998-01-31", "1999-01-01", "1999-01-02"]
    );
    let thirteenth = make(Daily, |rule| rule.by_month_day = vec![13, -1]);
    assert_eq!(
        first(4, &thirteenth, at(2024, 2, 13, 9, 0)),
        ["2024-02-13", "2024-02-29", "2024-03-13", "2024-03-31"]
    );
}

#[test]
fn weekly_rules_are_narrowed_by_month() {
    // Every Thursday, but only in June, July and August.
    let rule = make(Weekly, |rule| {
        rule.by_day = every(&[Thursday]);
        rule.by_month = vec![6, 7, 8];
    });
    let found = expand(
        &rule,
        at(1997, 6, 5, 9, 0),
        None,
        at(1997, 8, 20, 0, 0)..at(1998, 6, 12, 0, 0),
    );
    assert_eq!(
        days(&found),
        ["1997-08-21", "1997-08-28", "1998-06-04", "1998-06-11"]
    );
}

#[test]
fn every_other_week_on_three_days_until_a_date() {
    // RFC 5545: Monday, Wednesday and Friday of every other week, until
    // 24 December 1997.
    let rule = make(Weekly, |rule| {
        rule.interval = 2;
        rule.week_start = Sunday;
        rule.by_day = every(&[Monday, Wednesday, Friday]);
    });
    let start = at(1997, 9, 1, 9, 0);
    let found = expand(
        &rule,
        start,
        Some(at(1997, 12, 24, 0, 0)),
        start..DateTime::MAX,
    );
    assert_eq!(
        days(&found),
        [
            "1997-09-01",
            "1997-09-03",
            "1997-09-05",
            "1997-09-15",
            "1997-09-17",
            "1997-09-19",
            "1997-09-29",
            "1997-10-01",
            "1997-10-03",
            "1997-10-13",
            "1997-10-15",
            "1997-10-17",
            "1997-10-27",
            "1997-10-29",
            "1997-10-31",
            "1997-11-10",
            "1997-11-12",
            "1997-11-14",
            "1997-11-24",
            "1997-11-26",
            "1997-11-28",
            "1997-12-08",
            "1997-12-10",
            "1997-12-12",
            "1997-12-22"
        ]
    );
}
