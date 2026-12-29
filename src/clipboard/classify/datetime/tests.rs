use super::*;

fn on(year: u16, month: u8, day: u8) -> Option<Day> {
    Some(Day::Date {
        year: Some(year),
        month,
        day,
    })
}

fn yearless(month: u8, day: u8) -> Option<Day> {
    Some(Day::Date {
        year: None,
        month,
        day,
    })
}

fn at(hour: u8, minute: u8) -> Option<Clock> {
    Some(Clock { hour, minute })
}

fn day_of(text: &str) -> Option<Day> {
    parse(text).and_then(|when| when.day)
}

fn time_of(text: &str) -> Option<Clock> {
    parse(text).and_then(|when| when.time)
}

#[test]
fn numeric_dates_put_the_day_first() {
    for text in ["29/12/2026", "29-12-2026", "29.12.2026", "29/12/26"] {
        assert_eq!(day_of(text), on(2026, 12, 29), "{text}");
    }
    assert_eq!(day_of("03/04/2026"), on(2026, 4, 3));
    assert_eq!(day_of("1/2/2026"), on(2026, 2, 1));
    let alone = parse("29/12/2026").unwrap();
    assert_eq!(
        (alone.time, alone.until, alone.utc_offset),
        (None, None, None)
    );
}

#[test]
fn the_month_comes_first_only_when_nothing_else_fits() {
    assert_eq!(day_of("12/29/2026"), on(2026, 12, 29));
    assert_eq!(day_of("12-29-2026"), on(2026, 12, 29));
}

#[test]
fn year_first_dates_are_read() {
    assert_eq!(day_of("2026-12-29"), on(2026, 12, 29));
    assert_eq!(day_of("2026/12/29"), on(2026, 12, 29));
    assert_eq!(day_of("2026-1-5"), on(2026, 1, 5));
}

#[test]
fn written_dates_are_read_in_dutch() {
    assert_eq!(day_of("29 december 2026"), on(2026, 12, 29));
    assert_eq!(day_of("29 dec. 2026"), on(2026, 12, 29));
    assert_eq!(day_of("29 DECEMBER"), yearless(12, 29));
    assert_eq!(day_of("1 mei"), yearless(5, 1));
    assert_eq!(day_of("1e mei"), yearless(5, 1));
    assert_eq!(day_of("3 mrt 2027"), on(2027, 3, 3));
    assert_eq!(day_of("15 okt"), yearless(10, 15));
    assert_eq!(day_of("maandag 29 december 2026"), on(2026, 12, 29));
    assert_eq!(day_of("ma 29 dec"), yearless(12, 29));
    assert_eq!(day_of("di. 3 feb."), yearless(2, 3));
    assert_eq!(day_of("do 12 maart"), yearless(3, 12));
}

#[test]
fn written_dates_are_read_in_english() {
    assert_eq!(day_of("December 29, 2026"), on(2026, 12, 29));
    assert_eq!(day_of("Dec 29th, 2026"), on(2026, 12, 29));
    assert_eq!(day_of("Dec 29"), yearless(12, 29));
    assert_eq!(day_of("29th of December"), yearless(12, 29));
    assert_eq!(day_of("1st March 2027"), on(2027, 3, 1));
    assert_eq!(day_of("May 5"), yearless(5, 5));
    assert_eq!(day_of("Mon, Dec 29"), yearless(12, 29));
    assert_eq!(day_of("Monday, December 29, 2026"), on(2026, 12, 29));
    assert_eq!(day_of("Sept. 3rd"), yearless(9, 3));
}

#[test]
fn times_are_read_in_every_usual_notation() {
    for (text, hour, minute) in [
        ("14:30", 14, 30),
        ("9:05", 9, 5),
        ("0:00", 0, 0),
        ("23:59", 23, 59),
        ("14:30:15", 14, 30),
        ("14u30", 14, 30),
        ("14U30", 14, 30),
        ("14:30 uur", 14, 30),
        ("14.30 uur", 14, 30),
        ("14.30u", 14, 30),
        ("2:30 pm", 14, 30),
        ("2:30PM", 14, 30),
        ("2.30 pm", 14, 30),
        ("2pm", 14, 0),
        ("2 PM", 14, 0),
        ("9 a.m.", 9, 0),
        ("9:15 P.M.", 21, 15),
        ("12 am", 0, 0),
        ("12pm", 12, 0),
        ("12:30 am", 0, 30),
    ] {
        assert_eq!(time_of(text), at(hour, minute), "{text}");
        assert_eq!(day_of(text), None, "{text}");
    }
}

#[test]
fn a_bare_hour_needs_a_day_or_an_announcement() {
    for text in ["9 uur", "14u", "5 u", "14uur"] {
        assert_eq!(parse(text), None, "{text}");
    }
    assert_eq!(time_of("om 9 uur"), at(9, 0));
    assert_eq!(time_of("om 14u"), at(14, 0));
    assert_eq!(time_of("at 5pm"), at(17, 0));
    assert_eq!(time_of("morgen 9 uur"), at(9, 0));
    assert_eq!(time_of("vrijdag 14u"), at(14, 0));
}

#[test]
fn a_day_word_and_a_time_make_an_appointment() {
    for (text, day, hour, minute) in [
        ("morgen 14u30", Day::FromToday(1), 14, 30),
        ("morgen om 14:00", Day::FromToday(1), 14, 0),
        ("MORGEN 14U30", Day::FromToday(1), 14, 30),
        ("tomorrow at 2pm", Day::FromToday(1), 14, 0),
        ("vandaag 9u15", Day::FromToday(0), 9, 15),
        ("today, 18:00", Day::FromToday(0), 18, 0),
        ("overmorgen 10:00", Day::FromToday(2), 10, 0),
        ("vrijdag om 14:00", Day::Weekday(Weekday::Friday), 14, 0),
        ("Friday 2pm", Day::Weekday(Weekday::Friday), 14, 0),
        ("wo 8u30", Day::Weekday(Weekday::Wednesday), 8, 30),
        ("Sun, 11:00", Day::Weekday(Weekday::Sunday), 11, 0),
        (
            "zaterdag\u{a0}20:15",
            Day::Weekday(Weekday::Saturday),
            20,
            15,
        ),
    ] {
        let when = parse(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(
            (when.day, when.time),
            (Some(day), at(hour, minute)),
            "{text}"
        );
    }
}

#[test]
fn a_date_and_a_time_go_together() {
    for text in [
        "29/12/2026 14:30",
        "29 december 2026 om 14u30",
        "dinsdag 29/12/2026 om 14:30",
        "December 29, 2026 at 2:30 PM",
        "Tue, Dec 29, 2026, 14:30",
        "2026-12-29 14:30",
        "2026-12-29 14:30:00",
    ] {
        let when = parse(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(
            (when.day, when.time),
            (on(2026, 12, 29), at(14, 30)),
            "{text}"
        );
        assert_eq!(when.utc_offset, None, "{text}");
    }
}

#[test]
fn the_time_may_come_before_the_day() {
    for (text, day) in [
        ("2pm tomorrow", Day::FromToday(1)),
        ("14:00 morgen", Day::FromToday(1)),
        ("14:00 on Friday", Day::Weekday(Weekday::Friday)),
        ("14u op vrijdag", Day::Weekday(Weekday::Friday)),
    ] {
        let when = parse(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!((when.day, when.time), (Some(day), at(14, 0)), "{text}");
    }
    assert_eq!(day_of("10am, Dec 29"), yearless(12, 29));
}

#[test]
fn spans_keep_both_ends() {
    for text in [
        "14:00-15:30",
        "14:00 - 15:30",
        "14:00\u{2013}15:30",
        "14u00 tot 15u30",
        "van 14u tot 15u30",
        "from 2pm to 3:30pm",
        "2:00 pm until 3:30 pm",
    ] {
        let when = parse(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!((when.time, when.until), (at(14, 0), at(15, 30)), "{text}");
    }
    let dated = parse("vrijdag 9:00-10:00").unwrap();
    assert_eq!(dated.day, Some(Day::Weekday(Weekday::Friday)));
    assert_eq!((dated.time, dated.until), (at(9, 0), at(10, 0)));
    let iso = parse("2026-12-29 14:00-15:30").unwrap();
    assert_eq!((iso.until, iso.utc_offset), (at(15, 30), None));
}

#[test]
fn timestamps_keep_their_zone() {
    for (text, offset) in [
        ("2026-12-29T14:30", None),
        ("2026-12-29T14:30:00", None),
        ("2026-12-29T14:30:00Z", Some(0)),
        ("2026-12-29t14:30:00z", Some(0)),
        ("2026-12-29T14:30:00.123Z", Some(0)),
        ("2026-12-29T14:30:00+01:00", Some(60)),
        ("2026-12-29T14:30:00-05:00", Some(-300)),
        ("2026-12-29T14:30:00.5-0530", Some(-330)),
        ("2026-12-29T14:30+02", Some(120)),
        ("2026-12-29 14:30:00Z", Some(0)),
        ("2026-12-29 14:30:00 +0100", Some(60)),
    ] {
        let when = parse(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(
            (when.day, when.time),
            (on(2026, 12, 29), at(14, 30)),
            "{text}"
        );
        assert_eq!(when.utc_offset, offset, "{text}");
    }
}

#[test]
fn dates_that_do_not_exist_are_refused() {
    for text in [
        "32/12/2026",
        "0/12/2026",
        "29/13/2026",
        "13/13/2026",
        "29/02/2025",
        "31/04/2026",
        "30 februari",
        "31 juni 2026",
        "0 mei",
        "2026-13-01",
        "2026-12-32",
        "2026-00-10",
        "29/12/1850",
        "29/12/2300",
        "29 december 1492",
    ] {
        assert_eq!(parse(text), None, "{text}");
    }
    assert_eq!(day_of("29/02/2028"), on(2028, 2, 29));
    assert_eq!(day_of("29 februari"), yearless(2, 29));
    assert_eq!(parse("29/02/2100"), None);
    assert_eq!(day_of("29/02/2000"), on(2000, 2, 29));
}

#[test]
fn times_that_do_not_exist_are_refused() {
    for text in [
        "24:00",
        "25:00",
        "14:60",
        "14:5",
        "1:2",
        "14:30:60",
        "14:30:1",
        "13 pm",
        "0 am",
        "13:00 pm",
        "14u60",
        "14u3",
        "123:00",
        "2026-12-29T25:00",
        "2026-12-29T14:30+15:00",
        "2026-12-29T14:30+01:99",
    ] {
        assert_eq!(parse(text), None, "{text}");
    }
}

#[test]
fn single_words_and_loose_numbers_are_not_dates() {
    for text in [
        "",
        "morgen",
        "tomorrow",
        "vandaag",
        "vrijdag",
        "Friday",
        "ma",
        "do",
        "sun",
        "mei",
        "may",
        "March",
        "december 2026",
        "may 2026",
        "om",
        "at",
        "pm",
        "u",
        "29",
        "2026",
        "12/2026",
        "29/12",
        "1/2",
        "24/7",
        "10-12",
        "3.5",
        "14.30",
        "1.234,56",
        "1/2/3",
        "24/7/365",
        "29-12-26",
        "29.12.26",
        "1.2.3",
        "192.168.1.1",
        "2026-12",
        "10 - 12 - 2026",
        "29 / 12 / 2026",
    ] {
        assert_eq!(parse(text), None, "{text}");
    }
}

#[test]
fn anything_around_a_date_makes_it_prose() {
    for text in [
        "see you tomorrow at 2pm",
        "morgen misschien",
        "14u30 en later",
        "29 december was het koud",
        "tot morgen 14u",
        "2pm-ish",
        "v29.12.2026",
        "29/12/2026.",
        "29/12/2026 14:30 15:30",
        "14:00-",
        "van 14u",
        "morgen om",
        "morgen\n14u30",
        "2026-12-29T",
        "2026-12-29T14:30Zulu",
        "vrijdag 29",
        "3h",
        "2h30",
    ] {
        assert_eq!(parse(text), None, "{text:?}");
    }
}

#[test]
fn very_long_text_is_not_looked_at() {
    let long = format!("29 december 2026{}", " ".repeat(DATE_MAX_LENGTH));
    assert!(parse(&long).is_some(), "outer white space does not count");
    let long = format!("29{}december 2026", " ".repeat(DATE_MAX_LENGTH));
    assert_eq!(parse(&long), None);
}
