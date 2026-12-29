//! Whole feeds in the dialects of Google, Outlook and Apple, the zones they
//! define, and input that is plain wrong.

use super::*;
use crate::calendar::date::Span;
use crate::calendar::event::{EventTime, Reminder, ZoneRef};
use crate::calendar::rrule::Frequency;
use crate::calendar::testing::{date, hours, utc};
use crate::calendar::zone::Zones;

const GOOGLE: &str = "BEGIN:VCALENDAR
PRODID:-//Google Inc//Google Calendar 70.9054//EN
VERSION:2.0
CALSCALE:GREGORIAN
METHOD:PUBLISH
X-WR-CALNAME:Werk
X-WR-TIMEZONE:Europe/Brussels
BEGIN:VTIMEZONE
TZID:Europe/Brussels
X-LIC-LOCATION:Europe/Brussels
BEGIN:DAYLIGHT
TZOFFSETFROM:+0100
TZOFFSETTO:+0200
TZNAME:CEST
DTSTART:19700329T020000
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU
END:DAYLIGHT
BEGIN:STANDARD
TZOFFSETFROM:+0200
TZOFFSETTO:+0100
TZNAME:CET
DTSTART:19701025T030000
RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU
END:STANDARD
END:VTIMEZONE
BEGIN:VEVENT
DTSTART;TZID=Europe/Brussels:20240304T090000
DTEND;TZID=Europe/Brussels:20240304T093000
RRULE:FREQ=WEEKLY;BYDAY=MO
EXDATE;TZID=Europe/Brussels:20240401T090000
DTSTAMP:20240229T120000Z
UID:standup@google.com
CREATED:20240101T100000Z
DESCRIPTION:Dagelijkse stand-up\\, kort houden.\\nAgenda: zie de wiki van h
 et team
LAST-MODIFIED:20240201T100000Z
LOCATION:Vergaderzaal 2\\, Gent
SEQUENCE:2
STATUS:CONFIRMED
SUMMARY:Stand-up
TRANSP:OPAQUE
BEGIN:VALARM
ACTION:DISPLAY
DESCRIPTION:This is an event reminder
TRIGGER:-P0DT0H10M0S
END:VALARM
END:VEVENT
BEGIN:VEVENT
DTSTART;VALUE=DATE:20240510
DTEND;VALUE=DATE:20240513
DTSTAMP:20240229T120000Z
UID:weekend@google.com
SUMMARY:Weekend weg
TRANSP:TRANSPARENT
END:VEVENT
END:VCALENDAR
";

const OUTLOOK: &str = "BEGIN:VCALENDAR
METHOD:PUBLISH
PRODID:Microsoft Exchange Server 2010
VERSION:2.0
X-WR-CALNAME:Calendar
BEGIN:VTIMEZONE
TZID:Romance Standard Time
BEGIN:STANDARD
DTSTART:16010101T030000
TZOFFSETFROM:+0200
TZOFFSETTO:+0100
RRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=10
END:STANDARD
BEGIN:DAYLIGHT
DTSTART:16010101T020000
TZOFFSETFROM:+0100
TZOFFSETTO:+0200
RRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=3
END:DAYLIGHT
END:VTIMEZONE
BEGIN:VEVENT
UID:040000008200E00074C5B7101A82E00800000000
SUMMARY;LANGUAGE=nl-BE:Teamoverleg
DTSTART;TZID=Romance Standard Time:20240305T140000
DTEND;TZID=Romance Standard Time:20240305T150000
CLASS:PUBLIC
PRIORITY:5
DTSTAMP:20240301T080000Z
TRANSP:OPAQUE
STATUS:CONFIRMED
SEQUENCE:0
LOCATION;LANGUAGE=nl-BE:Microsoft Teams Meeting
X-MICROSOFT-CDO-BUSYSTATUS:BUSY
END:VEVENT
END:VCALENDAR
";

const APPLE: &str = "BEGIN:VCALENDAR
CALSCALE:GREGORIAN
PRODID:-//Apple Inc.//macOS 14.4//EN
VERSION:2.0
BEGIN:VTIMEZONE
TZID:America/New_York
BEGIN:DAYLIGHT
TZOFFSETFROM:-0500
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU
DTSTART:20070311T020000
TZNAME:EDT
TZOFFSETTO:-0400
END:DAYLIGHT
BEGIN:STANDARD
TZOFFSETFROM:-0400
RRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU
DTSTART:20071104T020000
TZNAME:EST
TZOFFSETTO:-0500
END:STANDARD
END:VTIMEZONE
BEGIN:VEVENT
CREATED:20240101T100000Z
DTEND;TZID=America/New_York:20240610T120000
DTSTART;TZID=America/New_York:20240610T110000
SUMMARY:Call met New York
UID:6F1C2D3E-0000-4000-8000-ABCDEF012345
BEGIN:VALARM
ACTION:AUDIO
ATTACH;VALUE=URI:Chord
TRIGGER:-PT15M
UID:alarm-1
X-WR-ALARMUID:alarm-1
END:VALARM
BEGIN:VALARM
ACTION:NONE
TRIGGER;VALUE=DATE-TIME:19760401T005545Z
END:VALARM
END:VEVENT
BEGIN:VEVENT
DTSTART;VALUE=DATE:20240229
DTEND;VALUE=DATE:20240301
RRULE:FREQ=YEARLY
SUMMARY:Verjaardag
UID:birthday
END:VEVENT
END:VCALENDAR
";

#[test]
fn a_google_feed_is_read_whole() {
    let feed = parse(GOOGLE.as_bytes()).unwrap();
    assert_eq!(feed.name.as_deref(), Some("Werk"));
    assert_eq!(
        (feed.events.len(), feed.skipped, feed.rules_left_out),
        (2, 0, 0)
    );
    let standup = &feed.events[0];
    assert_eq!(standup.uid, "standup@google.com");
    assert_eq!(
        standup.description,
        "Dagelijkse stand-up, kort houden.\nAgenda: zie de wiki van het team"
    );
    assert_eq!(standup.location, "Vergaderzaal 2, Gent");
    assert_eq!(standup.sequence, 2);
    assert_eq!(standup.recurrence.excluded.len(), 1);
    let rule = standup.recurrence.rule.as_ref().unwrap();
    assert_eq!(rule.frequency, Frequency::Weekly);
    assert_eq!(
        standup.reminders,
        [Reminder::before_start(Span::minutes(10))]
    );
    assert_eq!(
        feed.events[1].time,
        EventTime::AllDay {
            start: date(2024, 5, 10),
            end: date(2024, 5, 13)
        }
    );
    assert!(feed.events[1].transparent);
}

#[test]
fn the_line_ending_makes_no_difference() {
    let unix = parse(GOOGLE.as_bytes()).unwrap();
    let windows = parse(GOOGLE.replace('\n', "\r\n").as_bytes()).unwrap();
    let old_mac = parse(GOOGLE.replace('\n', "\r").as_bytes()).unwrap();
    assert_eq!(unix, windows);
    assert_eq!(unix, old_mac);
}

#[test]
fn a_zone_definition_gives_the_offsets_of_the_zone() {
    let google = parse(GOOGLE.as_bytes()).unwrap();
    let offset = |at| google.zones.offset_at("Europe/Brussels", at);
    assert_eq!(offset(utc(2024, 3, 31, 0, 59)), Some(hours(1)));
    assert_eq!(offset(utc(2024, 3, 31, 1, 0)), Some(hours(2)));
    assert_eq!(offset(utc(2024, 10, 27, 0, 59)), Some(hours(2)));
    assert_eq!(offset(utc(2024, 10, 27, 1, 0)), Some(hours(1)));
    assert_eq!(offset(utc(1969, 1, 1, 0, 0)), Some(hours(1)));

    let apple = parse(APPLE.as_bytes()).unwrap();
    let offset = |at| apple.zones.offset_at("America/New_York", at);
    assert_eq!(offset(utc(2024, 3, 10, 6, 59)), Some(hours(-5)));
    assert_eq!(offset(utc(2024, 3, 10, 7, 0)), Some(hours(-4)));
    assert_eq!(offset(utc(2024, 11, 3, 5, 59)), Some(hours(-4)));
    assert_eq!(offset(utc(2024, 11, 3, 6, 0)), Some(hours(-5)));
}

#[test]
fn an_outlook_feed_names_zones_the_windows_way() {
    let feed = parse(OUTLOOK.as_bytes()).unwrap();
    assert_eq!(feed.events.len(), 1);
    let event = &feed.events[0];
    assert_eq!(event.summary, "Teamoverleg");
    assert_eq!(event.location, "Microsoft Teams Meeting");
    let EventTime::Timed { start, .. } = &event.time else {
        panic!("expected a timed event");
    };
    assert_eq!(
        start.zone,
        ZoneRef::Named("Romance Standard Time".to_owned())
    );
    // The rules start in 1601 on a day they do not describe.
    let offset = |at| feed.zones.offset_at("Romance Standard Time", at);
    assert_eq!(offset(utc(2024, 1, 15, 12, 0)), Some(hours(1)));
    assert_eq!(offset(utc(2024, 3, 31, 1, 0)), Some(hours(2)));
    assert_eq!(offset(utc(2024, 10, 27, 1, 0)), Some(hours(1)));
}

#[test]
fn an_apple_feed_keeps_only_real_reminders() {
    let feed = parse(APPLE.as_bytes()).unwrap();
    assert_eq!(feed.name, None);
    assert_eq!(feed.events.len(), 2);
    assert_eq!(
        feed.events[0].reminders,
        [Reminder::before_start(Span::minutes(15))]
    );
    // The identifier of an alarm does not replace the event's.
    assert_eq!(feed.events[0].uid, "6F1C2D3E-0000-4000-8000-ABCDEF012345");
    let birthday = &feed.events[1];
    assert!(birthday.is_all_day());
    assert_eq!(
        birthday.recurrence.rule.as_ref().unwrap().frequency,
        Frequency::Yearly
    );
}

fn zone_feed(parts: &str) -> Feed {
    let text = format!(
        "BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\nTZID:Test/Zone\n{parts}END:VTIMEZONE\nEND:VCALENDAR\n"
    );
    parse(text.as_bytes()).unwrap()
}

#[test]
fn zone_rules_written_the_old_way_are_understood() {
    // "The Sunday among the 8th to the 14th" is the second Sunday.
    let feed = zone_feed(
        "BEGIN:DAYLIGHT\nDTSTART:20070311T020000\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\n\
         RRULE:FREQ=YEARLY;BYMONTH=3;BYMONTHDAY=8,9,10,11,12,13,14;BYDAY=SU\nEND:DAYLIGHT\n\
         BEGIN:STANDARD\nDTSTART:20071104T020000\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\n\
         RRULE:FREQ=YEARLY;BYMONTH=11;BYMONTHDAY=1,2,3,4,5,6,7;BYDAY=SU\nEND:STANDARD\n",
    );
    let offset = |at| feed.zones.offset_at("Test/Zone", at);
    assert_eq!(offset(utc(2024, 3, 10, 6, 59)), Some(hours(-5)));
    assert_eq!(offset(utc(2024, 3, 10, 7, 0)), Some(hours(-4)));
    assert_eq!(offset(utc(2024, 11, 3, 6, 0)), Some(hours(-5)));
}

#[test]
fn zone_rules_can_end_and_list_single_dates() {
    let feed = zone_feed(
        "BEGIN:DAYLIGHT\nDTSTART:19870405T020000\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\n\
         RRULE:FREQ=YEARLY;BYMONTH=4;BYDAY=1SU;UNTIL=20060402T070000Z\nEND:DAYLIGHT\n\
         BEGIN:STANDARD\nDTSTART:19871025T020000\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\n\
         RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU;UNTIL=20061029T060000Z\nEND:STANDARD\n\
         BEGIN:DAYLIGHT\nDTSTART:20070311T020000\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\n\
         RDATE:20080309T020000,20090308T020000\nEND:DAYLIGHT\n\
         BEGIN:STANDARD\nDTSTART:20071104T020000\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\n\
         RDATE:20081102T020000\nEND:STANDARD\n",
    );
    let offset = |at| feed.zones.offset_at("Test/Zone", at);
    assert_eq!(offset(utc(2006, 4, 2, 6, 59)), Some(hours(-5)));
    assert_eq!(offset(utc(2006, 4, 2, 7, 0)), Some(hours(-4)));
    assert_eq!(offset(utc(2006, 12, 1, 0, 0)), Some(hours(-5)));
    // In 2007 the April rule has ended and the listed dates apply.
    assert_eq!(offset(utc(2007, 3, 11, 7, 0)), Some(hours(-4)));
    assert_eq!(offset(utc(2007, 10, 30, 0, 0)), Some(hours(-4)));
    assert_eq!(offset(utc(2008, 3, 9, 6, 59)), Some(hours(-5)));
    assert_eq!(offset(utc(2008, 3, 9, 7, 0)), Some(hours(-4)));
    assert_eq!(offset(utc(2008, 11, 2, 6, 0)), Some(hours(-5)));
    assert_eq!(offset(utc(2009, 3, 8, 7, 0)), Some(hours(-4)));
}

#[test]
fn a_fixed_zone_needs_only_one_part() {
    let feed = zone_feed(
        "BEGIN:STANDARD\nDTSTART:19700101T000000\nTZOFFSETFROM:+0530\nTZOFFSETTO:+0530\n\
         END:STANDARD\n",
    );
    let offset = feed.zones.offset_at("Test/Zone", utc(2024, 7, 1, 0, 0));
    assert_eq!(offset.map(|offset| offset.as_seconds()), Some(19_800));
}

#[test]
fn a_zone_definition_that_cannot_be_followed_is_dropped_whole() {
    let good = "BEGIN:STANDARD\nDTSTART:19701025T030000\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0100\n\
                RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\nEND:STANDARD\n";
    for bad in [
        // No offsets.
        "BEGIN:DAYLIGHT\nDTSTART:19700329T020000\nEND:DAYLIGHT\n",
        // Not a yearly rule.
        "BEGIN:DAYLIGHT\nDTSTART:19700329T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\n\
         RRULE:FREQ=MONTHLY;BYDAY=-1SU\nEND:DAYLIGHT\n",
        // A rule that names no single day.
        "BEGIN:DAYLIGHT\nDTSTART:19700329T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\n\
         RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=SU\nEND:DAYLIGHT\n",
        "BEGIN:DAYLIGHT\nDTSTART:19700329T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\n\
         RRULE:FREQ=YEARLY;BYMONTH=3,4;BYDAY=-1SU\nEND:DAYLIGHT\n",
        "BEGIN:DAYLIGHT\nDTSTART:19700329T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\n\
         RRULE:nonsense\nEND:DAYLIGHT\n",
        "BEGIN:DAYLIGHT\nDTSTART:19700329T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+2500\n\
         END:DAYLIGHT\n",
    ] {
        let feed = zone_feed(&format!("{good}{bad}"));
        assert!(feed.zones.is_empty());
    }
    assert_eq!(zone_feed(good).zones.len(), 1);
    // A definition without a name or without parts is no zone either.
    let nameless =
        format!("BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\n{good}END:VTIMEZONE\nEND:VCALENDAR\n");
    assert!(parse(nameless.as_bytes()).unwrap().zones.is_empty());
    assert!(zone_feed("").zones.is_empty());
}

#[test]
fn no_cut_or_damaged_feed_makes_the_parser_panic() {
    for feed in [GOOGLE, OUTLOOK, APPLE] {
        let bytes = feed.as_bytes();
        for end in 0..bytes.len() {
            // Every result is fine; only a panic would fail this test.
            let _ = parse(&bytes[..end]);
        }
        // A fixed pseudo-random sequence, so a failure can be repeated.
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut damaged = bytes.to_vec();
        for _ in 0..1_000 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let position = (state >> 33) as usize % damaged.len();
            damaged[position] = (state >> 24) as u8;
            let _ = parse(&damaged);
        }
    }
}
