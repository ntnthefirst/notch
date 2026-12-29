use super::line::{ContentLine, Unfolder};
use super::{recur, value};
use crate::calendar::date::{Span, Weekday};
use crate::calendar::event::{When, ZoneRef, ZonedTime};
use crate::calendar::limits::{MAX_LINE_BYTES, MAX_RULE_LIST};
use crate::calendar::rrule::{End, Frequency, Until, WeekdayNum};
use crate::calendar::testing::{at, date, utc};

fn lines(feed: &[u8]) -> Vec<String> {
    let mut unfolder = Unfolder::new(feed);
    let mut line = Vec::new();
    let mut found = Vec::new();
    while unfolder.next_line(&mut line) {
        found.push(String::from_utf8_lossy(&line).into_owned());
    }
    found
}

#[test]
fn lines_end_with_crlf_lf_or_cr() {
    assert_eq!(lines(b"A:1\r\nB:2\r\n"), ["A:1", "B:2"]);
    assert_eq!(lines(b"A:1\nB:2\n"), ["A:1", "B:2"]);
    assert_eq!(lines(b"A:1\rB:2"), ["A:1", "B:2"]);
    assert_eq!(lines(b"A:1\r\n\r\nB:2"), ["A:1", "", "B:2"]);
    assert!(lines(b"").is_empty());
}

#[test]
fn folded_lines_are_joined() {
    assert_eq!(
        lines(b"SUMMARY:een lange\r\n  titel\r\n\tdie doorloopt\r\nB:2\r\n"),
        ["SUMMARY:een lange titeldie doorloopt", "B:2"]
    );
    assert_eq!(lines(b"A:1\n 2\n 3"), ["A:123"]);
}

#[test]
fn a_fold_in_the_middle_of_a_character_is_repaired() {
    // "é" is two bytes; some programs fold between them.
    assert_eq!(
        lines(b"SUMMARY:caf\xC3\r\n \xA9\r\n"),
        ["SUMMARY:caf\u{e9}"]
    );
}

#[test]
fn a_byte_order_mark_is_skipped() {
    assert_eq!(
        lines(b"\xEF\xBB\xBFBEGIN:VCALENDAR\r\n"),
        ["BEGIN:VCALENDAR"]
    );
}

#[test]
fn a_line_that_is_too_long_comes_back_empty() {
    let mut feed = b"A:1\r\nATTACH:".to_vec();
    feed.extend(std::iter::repeat_n(b'x', MAX_LINE_BYTES));
    feed.extend_from_slice(b"\r\n more\r\nB:2\r\n");
    assert_eq!(lines(&feed), ["A:1", "", "B:2"]);
}

#[test]
fn a_line_splits_into_name_parameters_and_value() {
    let line = ContentLine::parse("DTSTART;TZID=Europe/Brussels;VALUE=DATE-TIME:20240304T090000");
    let line = line.unwrap();
    assert_eq!(line.name, "DTSTART");
    assert_eq!(line.value, "20240304T090000");
    assert_eq!(line.parameter("TZID"), Some("Europe/Brussels"));
    assert_eq!(line.parameter("value"), Some("DATE-TIME"));
    assert_eq!(line.parameter("RANGE"), None);
    assert!(line.is("dtstart"));

    let plain = ContentLine::parse("SUMMARY:Lunch: broodjes").unwrap();
    assert_eq!(plain.value, "Lunch: broodjes");
    assert_eq!(plain.parameter("TZID"), None);
}

#[test]
fn quoted_parameters_may_hold_colons_and_semicolons() {
    let line =
        ContentLine::parse("DTSTART;TZID=\"(UTC+01:00) Brussels; Paris\";X=1:20240304T090000");
    let line = line.unwrap();
    assert_eq!(line.parameter("TZID"), Some("(UTC+01:00) Brussels; Paris"));
    assert_eq!(line.parameter("X"), Some("1"));
    assert_eq!(line.value, "20240304T090000");
}

#[test]
fn lines_without_a_name_or_a_value_are_not_lines() {
    assert!(ContentLine::parse("").is_none());
    assert!(ContentLine::parse("no value here").is_none());
    assert!(ContentLine::parse(":value").is_none());
    assert!(ContentLine::parse(";X=1:value").is_none());
    assert!(ContentLine::parse("NAME;X=\"unclosed:value").is_none());
    assert_eq!(ContentLine::parse("NAME:").unwrap().value, "");
}

#[test]
fn text_is_unescaped_and_cleaned() {
    assert_eq!(
        value::text(r"a\, b\; c\\ d\n e\N f", 100),
        "a, b; c\\ d\n e\n f"
    );
    assert_eq!(value::text(r"odd \x escape", 100), "odd x escape");
    assert_eq!(value::text("trailing \\", 100), "trailing ");
    assert_eq!(value::text("tab\there\u{7}\r!", 100), "tab here!");
    assert_eq!(value::text("abcdef", 3), "abc");
    assert_eq!(value::text("\u{e9}\u{e9}\u{e9}", 2), "\u{e9}\u{e9}");
    assert_eq!(value::text("", 3), "");
}

#[test]
fn dates_and_date_times_are_read_by_shape() {
    assert_eq!(value::date("20240229"), Some(date(2024, 2, 29)));
    assert_eq!(value::date("20230229"), None);
    assert_eq!(value::date("2024-02-29"), None);
    assert_eq!(value::date("2024022"), None);
    assert_eq!(value::date("+2024022"), None);
    assert_eq!(
        value::date_time("20240229T093000"),
        Some((at(2024, 2, 29, 9, 30), false))
    );
    assert_eq!(
        value::date_time("20240229T093000Z"),
        Some((at(2024, 2, 29, 9, 30), true))
    );
    assert_eq!(
        value::date_time("20240229t0930z"),
        Some((at(2024, 2, 29, 9, 30), true))
    );
    // A leap second is the last second of the minute.
    let (leap, _) = value::date_time("20161231T235960Z").unwrap();
    assert_eq!(leap.time().second(), 59);
    for broken in [
        "20240229",
        "20240229T",
        "20240229T2500",
        "20240229T09300",
        "T0930",
    ] {
        assert_eq!(value::date_time(broken), None, "{broken}");
    }
}

#[test]
fn a_start_is_a_day_or_a_reading_in_a_zone() {
    let reading = |local, zone| Some(When::Time(ZonedTime { local, zone }));
    let nine = at(2024, 3, 4, 9, 0);
    assert_eq!(
        value::when("20240304", None),
        Some(When::Day(date(2024, 3, 4)))
    );
    // A date stays a date even when the feed claims a zone for it.
    assert_eq!(
        value::when("20240304", Some("Europe/Brussels")),
        Some(When::Day(date(2024, 3, 4)))
    );
    assert_eq!(
        value::when(" 20240304T090000 ", None),
        reading(nine, ZoneRef::Floating)
    );
    assert_eq!(
        value::when("20240304T090000Z", Some("Europe/Brussels")),
        reading(nine, ZoneRef::Utc)
    );
    assert_eq!(
        value::when("20240304T090000", Some("Europe/Brussels")),
        reading(nine, ZoneRef::Named("Europe/Brussels".to_owned()))
    );
    assert_eq!(
        value::when(
            "20240304T090000",
            Some("/mozilla.org/20050126_1/Europe/Brussels")
        ),
        reading(nine, ZoneRef::Named("Europe/Brussels".to_owned()))
    );
    assert_eq!(
        value::when("20240304T090000", Some("  ")),
        reading(nine, ZoneRef::Floating)
    );
    assert_eq!(value::when("soon", None), None);
    assert_eq!(
        value::instant("20240304T090000Z"),
        Some(utc(2024, 3, 4, 9, 0))
    );
    assert_eq!(value::instant("20240304T090000"), None);
}

#[test]
fn durations_add_up_their_parts() {
    assert_eq!(value::duration("PT1H30M"), Some(Span::minutes(90)));
    assert_eq!(value::duration("P1D"), Some(Span::days(1)));
    assert_eq!(value::duration("P2W"), Some(Span::weeks(2)));
    assert_eq!(value::duration("-PT15M"), Some(Span::minutes(-15)));
    assert_eq!(value::duration("+P1DT2H3M4S"), Some(Span::seconds(93_784)));
    assert_eq!(value::duration("-P0DT0H10M0S"), Some(Span::minutes(-10)));
    assert_eq!(value::duration("pt45m"), Some(Span::minutes(45)));
    assert_eq!(value::duration("PT0S"), Some(Span::ZERO));
    for broken in [
        "",
        "P",
        "PT",
        "1H",
        "P1H",
        "PT1D",
        "P1",
        "PT1",
        "PTH",
        "P1D2",
        "P1T1H",
        "PT1H1H1X",
        "P99999999999999999999D",
        "PT9223372036854775807H",
    ] {
        assert_eq!(value::duration(broken), None, "{broken}");
    }
}

#[test]
fn utc_offsets_have_a_sign_and_four_or_six_digits() {
    let seconds = |raw| value::utc_offset(raw).map(|offset| offset.as_seconds());
    assert_eq!(seconds("+0100"), Some(3_600));
    assert_eq!(seconds("-0500"), Some(-18_000));
    assert_eq!(seconds("+053000"), Some(19_800));
    assert_eq!(seconds("-000000"), Some(0));
    assert_eq!(seconds("+001730"), Some(1_050));
    for broken in [
        "0100", "+01", "+01:00", "+0160", "+2400", "+9900", "+01000", "+010060",
    ] {
        assert_eq!(seconds(broken), None, "{broken}");
    }
}

#[test]
fn a_rule_is_read_part_by_part() {
    let rule = recur::rule("FREQ=MONTHLY;INTERVAL=2;COUNT=10;BYDAY=1SU,-1SU;WKST=SU").unwrap();
    assert_eq!(rule.frequency, Frequency::Monthly);
    assert_eq!(rule.interval, 2);
    assert_eq!(rule.end, End::Count(10));
    assert_eq!(
        rule.by_day,
        [
            WeekdayNum::nth(1, Weekday::Sunday),
            WeekdayNum::nth(-1, Weekday::Sunday)
        ]
    );
    assert_eq!(rule.week_start, Weekday::Sunday);

    let rule = recur::rule("freq=yearly;bymonth=1,7;bymonthday=-1,15;bysetpos=-1;x-extra=1");
    let rule = rule.unwrap();
    assert_eq!(rule.frequency, Frequency::Yearly);
    assert_eq!(rule.interval, 1);
    assert_eq!(rule.end, End::Never);
    assert_eq!(rule.by_month, [1, 7]);
    assert_eq!(rule.by_month_day, [-1, 15]);
    assert_eq!(rule.by_set_pos, [-1]);
    assert_eq!(rule.week_start, Weekday::Monday);

    let weekly = recur::rule("FREQ=WEEKLY;BYDAY=MO, we ,FR,").unwrap();
    assert_eq!(weekly.by_day.len(), 3);
    assert_eq!(weekly.by_day[1], WeekdayNum::every(Weekday::Wednesday));
}

#[test]
fn a_rule_ends_on_a_day_a_reading_or_an_instant() {
    let end = |raw| recur::rule(raw).unwrap().end;
    assert_eq!(
        end("FREQ=DAILY;UNTIL=20240630"),
        End::Until(Until::Day(date(2024, 6, 30)))
    );
    assert_eq!(
        end("FREQ=DAILY;UNTIL=20240630T235959"),
        End::Until(Until::Local(
            at(2024, 6, 30, 23, 59).plus(Span::seconds(59))
        ))
    );
    assert_eq!(
        end("FREQ=DAILY;UNTIL=20240630T215959Z"),
        End::Until(Until::Utc(utc(2024, 6, 30, 21, 59).plus(Span::seconds(59))))
    );
}

#[test]
fn rules_that_cannot_be_followed_are_refused() {
    for raw in [
        "",
        "INTERVAL=2",
        "FREQ=HOURLY",
        "FREQ=MINUTELY;INTERVAL=15",
        "FREQ=FORTNIGHTLY",
        "FREQ=DAILY;INTERVAL=0",
        "FREQ=DAILY;INTERVAL=-1",
        "FREQ=DAILY;COUNT=many",
        "FREQ=DAILY;UNTIL=tomorrow",
        "FREQ=WEEKLY;BYDAY=XX",
        "FREQ=WEEKLY;BYDAY=0MO",
        "FREQ=WEEKLY;BYDAY=54MO",
        "FREQ=WEEKLY;BYDAY=M",
        "FREQ=WEEKLY;WKST=1",
        "FREQ=MONTHLY;BYMONTHDAY=0",
        "FREQ=MONTHLY;BYMONTHDAY=32",
        "FREQ=YEARLY;BYMONTH=13",
        "FREQ=MONTHLY;BYSETPOS=0",
        "FREQ=MONTHLY;BYSETPOS=367",
        "FREQ=YEARLY;BYWEEKNO=20",
        "FREQ=YEARLY;BYYEARDAY=100",
        "FREQ=DAILY;BYHOUR=9,17",
    ] {
        assert!(recur::rule(raw).is_none(), "{raw}");
    }
    let long = format!("FREQ=MONTHLY;BYMONTHDAY={}", "1,".repeat(MAX_RULE_LIST + 1));
    assert!(recur::rule(&long).is_none());
    let just_fits = format!("FREQ=MONTHLY;BYMONTHDAY={}", "1,".repeat(MAX_RULE_LIST));
    assert!(recur::rule(&just_fits).is_some());
}
