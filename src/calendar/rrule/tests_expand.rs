use super::*;
use crate::calendar::date::Span;
use crate::calendar::limits::MAX_OCCURRENCES;
use crate::calendar::testing::{at, days};

fn make(frequency: Frequency, change: impl FnOnce(&mut Rule)) -> Rule {
    let mut rule = Rule::new(frequency);
    change(&mut rule);
    rule
}

fn every(weekdays: &[Weekday]) -> Vec<WeekdayNum> {
    weekdays.iter().copied().map(WeekdayNum::every).collect()
}

#[test]
fn a_daily_rule_yields_the_days_inside_the_window() {
    let daily = Rule::new(Frequency::Daily);
    let start = at(2024, 1, 1, 9, 0);
    let found = expand(
        &daily,
        start,
        None,
        at(2024, 1, 3, 0, 0)..at(2024, 1, 6, 0, 0),
    );
    assert_eq!(
        found,
        [
            at(2024, 1, 3, 9, 0),
            at(2024, 1, 4, 9, 0),
            at(2024, 1, 5, 9, 0)
        ]
    );
}

#[test]
fn the_window_starts_inclusive_and_ends_exclusive() {
    let daily = Rule::new(Frequency::Daily);
    let start = at(2024, 1, 1, 9, 0);
    let found = expand(
        &daily,
        start,
        None,
        at(2024, 1, 3, 9, 0)..at(2024, 1, 5, 9, 0),
    );
    assert_eq!(days(&found), ["2024-01-03", "2024-01-04"]);
    assert!(expand(&daily, start, None, start..start).is_empty());
    let backwards = at(2024, 1, 5, 0, 0)..at(2024, 1, 3, 0, 0);
    assert!(expand(&daily, start, None, backwards).is_empty());
}

#[test]
fn nothing_happens_before_the_first_occurrence() {
    let daily = Rule::new(Frequency::Daily);
    let start = at(2024, 1, 10, 9, 0);
    let found = expand(
        &daily,
        start,
        None,
        at(2024, 1, 1, 0, 0)..at(2024, 1, 12, 0, 0),
    );
    assert_eq!(days(&found), ["2024-01-10", "2024-01-11"]);
    let before = at(2023, 1, 1, 0, 0)..at(2024, 1, 10, 9, 0);
    assert!(expand(&daily, start, None, before).is_empty());
}

#[test]
fn an_interval_skips_periods() {
    let every_third_day = make(Frequency::Daily, |rule| rule.interval = 3);
    let start = at(2024, 2, 25, 8, 0);
    let found = expand(
        &every_third_day,
        start,
        None,
        at(2024, 2, 26, 0, 0)..at(2024, 3, 9, 0, 0),
    );
    assert_eq!(
        days(&found),
        ["2024-02-28", "2024-03-02", "2024-03-05", "2024-03-08"]
    );
}

#[test]
fn a_count_includes_the_first_occurrence() {
    let five_days = make(Frequency::Daily, |rule| rule.end = End::Count(5));
    let start = at(2024, 1, 1, 9, 0);
    let all = expand(&five_days, start, None, DateTime::MIN..DateTime::MAX);
    assert_eq!(
        days(&all),
        [
            "2024-01-01",
            "2024-01-02",
            "2024-01-03",
            "2024-01-04",
            "2024-01-05"
        ]
    );
    // A window further on still counts from the start.
    let late = expand(&five_days, start, None, at(2024, 1, 4, 0, 0)..DateTime::MAX);
    assert_eq!(days(&late), ["2024-01-04", "2024-01-05"]);
    let after = expand(&five_days, start, None, at(2024, 1, 6, 0, 0)..DateTime::MAX);
    assert!(after.is_empty());
    let none = make(Frequency::Daily, |rule| rule.end = End::Count(0));
    assert!(expand(&none, start, None, DateTime::MIN..DateTime::MAX).is_empty());
    let once = make(Frequency::Daily, |rule| rule.end = End::Count(1));
    assert_eq!(
        expand(&once, start, None, DateTime::MIN..DateTime::MAX),
        [start]
    );
}

#[test]
fn an_end_reading_is_inclusive() {
    let daily = Rule::new(Frequency::Daily);
    let start = at(2024, 1, 1, 9, 0);
    let window = DateTime::MIN..DateTime::MAX;
    let through = expand(&daily, start, Some(at(2024, 1, 3, 9, 0)), window.clone());
    assert_eq!(days(&through), ["2024-01-01", "2024-01-02", "2024-01-03"]);
    let short = expand(&daily, start, Some(at(2024, 1, 3, 8, 59)), window.clone());
    assert_eq!(days(&short), ["2024-01-01", "2024-01-02"]);
    // An end before the start still leaves the event itself.
    let early = expand(&daily, start, Some(at(2023, 1, 1, 0, 0)), window);
    assert_eq!(early, [start]);
}

#[test]
fn a_weekly_rule_without_weekdays_keeps_the_weekday_of_the_start() {
    let weekly = Rule::new(Frequency::Weekly);
    let start = at(2024, 5, 15, 14, 30);
    let found = expand(&weekly, start, None, start..at(2024, 6, 6, 0, 0));
    assert_eq!(
        days(&found),
        ["2024-05-15", "2024-05-22", "2024-05-29", "2024-06-05"]
    );
    assert!(
        found
            .iter()
            .all(|at| at.date().weekday() == Weekday::Wednesday)
    );
    assert!(found.iter().all(|at| at.time() == start.time()));
}

#[test]
fn weekdays_of_the_first_week_before_the_start_are_left_out() {
    let rule = make(Frequency::Weekly, |rule| {
        rule.by_day = every(&[Weekday::Monday, Weekday::Wednesday, Weekday::Friday]);
        rule.end = End::Count(5);
    });
    // A Wednesday: the Monday of that week is not an occurrence.
    let start = at(2024, 5, 15, 9, 0);
    let found = expand(&rule, start, None, DateTime::MIN..DateTime::MAX);
    assert_eq!(
        days(&found),
        [
            "2024-05-15",
            "2024-05-17",
            "2024-05-20",
            "2024-05-22",
            "2024-05-24"
        ]
    );
}

#[test]
fn the_first_day_of_the_week_decides_which_days_share_a_week() {
    // The example of RFC 5545: every other week on Tuesday and Sunday.
    let start = at(1997, 8, 5, 9, 0);
    let window = DateTime::MIN..DateTime::MAX;
    let mut rule = make(Frequency::Weekly, |rule| {
        rule.interval = 2;
        rule.end = End::Count(4);
        rule.by_day = every(&[Weekday::Tuesday, Weekday::Sunday]);
    });
    let monday_first = expand(&rule, start, None, window.clone());
    assert_eq!(
        days(&monday_first),
        ["1997-08-05", "1997-08-10", "1997-08-19", "1997-08-24"]
    );
    rule.week_start = Weekday::Sunday;
    let sunday_first = expand(&rule, start, None, window);
    assert_eq!(
        days(&sunday_first),
        ["1997-08-05", "1997-08-17", "1997-08-19", "1997-08-31"]
    );
}

#[test]
fn a_start_the_rule_would_not_pick_still_counts_as_the_first() {
    let mondays = make(Frequency::Weekly, |rule| {
        rule.by_day = every(&[Weekday::Monday]);
        rule.end = End::Count(3);
    });
    // A Tuesday.
    let start = at(2024, 5, 14, 9, 0);
    let found = expand(&mondays, start, None, DateTime::MIN..DateTime::MAX);
    assert_eq!(days(&found), ["2024-05-14", "2024-05-20", "2024-05-27"]);
}

#[test]
fn a_far_window_is_reached_without_walking_there() {
    let daily = Rule::new(Frequency::Daily);
    let start = at(1, 1, 1, 12, 0);
    let found = expand(
        &daily,
        start,
        None,
        at(9000, 6, 1, 0, 0)..at(9000, 6, 3, 0, 0),
    );
    assert_eq!(days(&found), ["9000-06-01", "9000-06-02"]);

    let monthly = make(Frequency::Monthly, |rule| rule.interval = 5);
    let found = expand(
        &monthly,
        start,
        None,
        at(9000, 1, 1, 0, 0)..at(9001, 1, 1, 0, 0),
    );
    assert_eq!(found.len(), 2);
    let yearly = make(Frequency::Yearly, |rule| rule.interval = 7);
    let found = expand(
        &yearly,
        start,
        None,
        at(8990, 1, 1, 0, 0)..at(9010, 1, 1, 0, 0),
    );
    assert_eq!(days(&found), ["8996-01-01", "9003-01-01"]);
}

#[test]
fn the_work_is_bounded_for_any_rule_and_window() {
    let start = at(1, 1, 1, 0, 0);
    let everything = DateTime::MIN..DateTime::MAX;
    let daily = Rule::new(Frequency::Daily);
    assert_eq!(
        expand(&daily, start, None, everything.clone()).len(),
        MAX_OCCURRENCES
    );

    // A rule that never matches: 30 February.
    let never = make(Frequency::Yearly, |rule| {
        rule.by_month = vec![2];
        rule.by_month_day = vec![30];
        rule.end = End::Count(5);
    });
    assert_eq!(expand(&never, start, None, everything.clone()), [start]);

    let counted = make(Frequency::Daily, |rule| rule.end = End::Count(u32::MAX));
    let late = at(9999, 1, 1, 0, 0)..DateTime::MAX;
    assert!(expand(&counted, start, None, late).is_empty());

    for frequency in [
        Frequency::Daily,
        Frequency::Weekly,
        Frequency::Monthly,
        Frequency::Yearly,
    ] {
        let sparse = make(frequency, |rule| rule.interval = u32::MAX);
        assert_eq!(expand(&sparse, start, None, everything.clone()), [start]);
        let zero = make(frequency, |rule| rule.interval = 0);
        assert!(!expand(&zero, start, None, start..at(1, 3, 1, 0, 0)).is_empty());
    }
}

#[test]
fn the_edges_of_the_calendar_do_not_break_a_rule() {
    let last_week = DateTime::MAX.plus(Span::days(-3));
    for frequency in [
        Frequency::Daily,
        Frequency::Weekly,
        Frequency::Monthly,
        Frequency::Yearly,
    ] {
        let found = expand(
            &Rule::new(frequency),
            last_week,
            None,
            DateTime::MIN..DateTime::MAX,
        );
        assert_eq!(found.first(), Some(&last_week));
        assert!(found.len() <= 4);
    }
    // A week that begins before the first supported day.
    let sundays = make(Frequency::Weekly, |rule| {
        rule.week_start = Weekday::Sunday;
        rule.by_day = every(&[Weekday::Sunday, Weekday::Monday]);
    });
    let found = expand(
        &sundays,
        DateTime::MIN,
        None,
        DateTime::MIN..at(1, 1, 9, 0, 0),
    );
    assert_eq!(days(&found), ["0001-01-01", "0001-01-07", "0001-01-08"]);
}
