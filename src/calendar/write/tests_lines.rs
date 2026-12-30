//! The file itself: its lines, their length and what cannot get into them.

use super::tests::{round_trip, timed};
use super::value::duration;
use super::*;
use crate::calendar::date::Span;
use crate::calendar::testing::{date, utc};

fn stamp() -> Timestamp {
    utc(2026, 3, 4, 9, 0)
}

#[test]
fn a_small_calendar_is_written_line_by_line() {
    let mut lunch = timed("lunch-1", "Lunch, met Sam");
    lunch.location = "Otomat; Gent".to_owned();
    lunch.reminders = vec![Reminder::before_start(Span::minutes(15))];
    let birthday = Event::new(
        "birthday-1".to_owned(),
        "Verjaardag Mila".to_owned(),
        EventTime::AllDay {
            start: date(2026, 6, 3),
            end: date(2026, 6, 4),
        },
    );
    let expected = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Notch//Calendar//EN",
        "CALSCALE:GREGORIAN",
        "X-WR-CALNAME:Thuis",
        "BEGIN:VEVENT",
        "UID:lunch-1",
        "DTSTAMP:20260304T090000Z",
        "DTSTART;TZID=Europe/Brussels:20260305T120000",
        "DTEND;TZID=Europe/Brussels:20260305T133000",
        "SUMMARY:Lunch\\, met Sam",
        "LOCATION:Otomat\\; Gent",
        "BEGIN:VALARM",
        "ACTION:DISPLAY",
        "DESCRIPTION:Lunch\\, met Sam",
        "TRIGGER:-PT15M",
        "END:VALARM",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:birthday-1",
        "DTSTAMP:20260304T090000Z",
        "DTSTART;VALUE=DATE:20260603",
        "DTEND;VALUE=DATE:20260604",
        "SUMMARY:Verjaardag Mila",
        "END:VEVENT",
        "END:VCALENDAR",
        "",
    ]
    .join("\r\n");
    assert_eq!(write(&[lunch, birthday], Some("Thuis"), stamp()), expected);
}

/// Checks the shape every file must have: lines that end in CR LF and
/// are at most 75 bytes long.
fn assert_well_formed(written: &str) {
    assert!(written.ends_with("\r\n"));
    assert_eq!(
        written.matches('\n').count(),
        written.matches("\r\n").count()
    );
    assert_eq!(
        written.matches('\r').count(),
        written.matches("\r\n").count()
    );
    for line in written.split_terminator("\r\n") {
        assert!(line.len() <= MAX_LINE_BYTES, "{} bytes", line.len());
        assert!(!line.is_empty());
    }
}

#[test]
fn long_lines_are_folded_without_cutting_a_character() {
    // Characters of one to four bytes, at every offset from the fold.
    let fillers = ["a", "\u{e9}", "\u{20ac}", "\u{10348}"];
    for filler in fillers {
        for lead in 0..8 {
            let summary = format!("{}{}", "x".repeat(lead), filler.repeat(200));
            let mut event = timed("fold", &summary);
            event.description = format!("{summary}\n{summary}");
            let written = write(std::slice::from_ref(&event), None, stamp());
            assert_well_formed(&written);
            let back = round_trip(std::slice::from_ref(&event));
            assert_eq!(back[0].summary, summary);
            assert_eq!(back[0].description, event.description);
        }
    }
}

#[test]
fn a_line_of_exactly_the_limit_is_not_folded() {
    let fits = "x".repeat(MAX_LINE_BYTES - "SUMMARY:".len());
    let written = write(&[timed("fits", &fits)], None, stamp());
    assert!(written.contains(&format!("\r\nSUMMARY:{fits}\r\nEND:VEVENT")));

    let one_more = format!("{fits}y");
    let written = write(&[timed("more", &one_more)], None, stamp());
    assert!(written.contains(&format!("\r\nSUMMARY:{fits}\r\n y\r\nEND:VEVENT")));
    assert_well_formed(&written);
}

#[test]
fn folding_keeps_the_spaces_of_the_text() {
    // A fold right before and right after a space must not lose it.
    for lead in 60..80 {
        let summary = format!("{} {} end", "a".repeat(lead), "b".repeat(lead));
        let back = round_trip(&[timed("spaces", &summary)]);
        assert_eq!(back[0].summary, summary);
    }
}

#[test]
fn no_text_can_start_a_line_of_its_own() {
    let attack = "Lunch\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:planted\rSUMMARY:x\nRRULE:FREQ=DAILY";
    let mut event = timed(attack, attack);
    event.location = attack.to_owned();
    event.description = attack.to_owned();
    event.url = attack.to_owned();
    let mut day = timed("zone", "Zone");
    if let EventTime::Timed { start, .. } = &mut day.time {
        start.zone = crate::calendar::event::ZoneRef::Named(
            "Europe/Brussels\r\nRRULE:FREQ=DAILY\";X=\"y:z".to_owned(),
        );
    }
    let written = write(&[event, day], Some(attack), stamp());
    assert_well_formed(&written);
    let unfolded = written.replace("\r\n ", "");
    for line in unfolded.split_terminator("\r\n") {
        assert!(!line.starts_with("RRULE"), "a planted rule");
        assert!(!line.starts_with("UID:planted"), "a planted event");
    }
    assert_eq!(unfolded.matches("BEGIN:VEVENT\r\n").count(), 2);
    assert_eq!(unfolded.matches("\r\nEND:VEVENT\r\n").count(), 2);

    let feed = crate::calendar::ical::parse(written.as_bytes()).unwrap();
    assert_eq!(feed.events.len(), 2);
    assert!(feed.events.iter().all(|event| event.recurrence.is_empty()));
    // The line breaks came back as line breaks inside the text.
    assert!(feed.events[0].summary.starts_with("Lunch\nEND:VEVENT\n"));
}

#[test]
fn control_characters_are_dropped_as_the_reader_drops_them() {
    let event = timed("control", "a\u{0}b\u{7}c\td\u{1b}[31me\u{7f}f\u{85}g");
    let back = round_trip(&[event]);
    assert_eq!(back[0].summary, "abc d[31mefg");
}

#[test]
fn a_zone_without_a_name_is_written_without_one() {
    let mut event = timed("nameless", "Zonder zone");
    if let EventTime::Timed { start, end } = &mut event.time {
        start.zone = crate::calendar::event::ZoneRef::Named(" \"\" ".to_owned());
        end.zone = crate::calendar::event::ZoneRef::Named(String::new());
    }
    let written = write(&[event], None, stamp());
    assert!(written.contains("\r\nDTSTART:20260305T120000\r\n"));
    assert!(written.contains("\r\nDTEND:20260305T133000\r\n"));
}

#[test]
fn lengths_of_time_are_spelled_in_days_and_clock_units() {
    let spelled = [
        (0, "PT0S"),
        (1, "PT1S"),
        (-1, "-PT1S"),
        (60, "PT1M"),
        (-900, "-PT15M"),
        (3_600, "PT1H"),
        (5_400, "PT1H30M"),
        (86_400, "P1D"),
        (-86_400, "-P1D"),
        (90_000, "P1DT1H"),
        (90_061, "P1DT1H1M1S"),
        (-1_209_600, "-P14D"),
        (86_401, "P1DT1S"),
    ];
    for (seconds, text) in spelled {
        assert_eq!(duration(Span::seconds(seconds)), text);
    }
    // The furthest a length can go, either way.
    assert!(duration(Span::seconds(i64::MIN)).starts_with("-P"));
    assert!(duration(Span::seconds(i64::MAX)).starts_with('P'));
}
