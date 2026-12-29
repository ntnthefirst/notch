use super::*;
use crate::calendar::date::{DateTime, Span};
use crate::calendar::event::{EventTime, Reminder, Status, When, ZoneRef, ZonedTime};
use crate::calendar::limits::{MAX_NESTING, MAX_REMINDERS, MAX_TITLE_CHARS};
use crate::calendar::testing::{at, date, utc};

/// A feed with one event made of the given lines.
fn feed_with(event_lines: &str) -> Feed {
    let text = format!("BEGIN:VCALENDAR\nBEGIN:VEVENT\n{event_lines}\nEND:VEVENT\nEND:VCALENDAR\n");
    parse(text.as_bytes()).unwrap()
}

fn event(event_lines: &str) -> Event {
    let mut feed = feed_with(event_lines);
    assert_eq!(feed.events.len(), 1);
    feed.events.remove(0)
}

fn reading(local: DateTime, zone: &str) -> ZonedTime {
    ZonedTime {
        local,
        zone: ZoneRef::Named(zone.to_owned()),
    }
}

#[test]
fn an_event_keeps_its_fields() {
    let event = event(
        "UID:abc-123\n\
         SUMMARY:Tandarts\\, controle\n\
         LOCATION:Kouter 1\\, Gent\n\
         DESCRIPTION:Kaart meenemen\\nen op tijd zijn\n\
         URL:https://example.org/afspraak\n\
         DTSTART;TZID=Europe/Brussels:20240304T143000\n\
         DTEND;TZID=Europe/Brussels:20240304T150000\n\
         STATUS:TENTATIVE\n\
         TRANSP:TRANSPARENT\n\
         SEQUENCE:3",
    );
    assert_eq!(event.uid, "abc-123");
    assert_eq!(event.summary, "Tandarts, controle");
    assert_eq!(event.location, "Kouter 1, Gent");
    assert_eq!(event.description, "Kaart meenemen\nen op tijd zijn");
    assert_eq!(event.url, "https://example.org/afspraak");
    assert_eq!(
        event.time,
        EventTime::Timed {
            start: reading(at(2024, 3, 4, 14, 30), "Europe/Brussels"),
            end: reading(at(2024, 3, 4, 15, 0), "Europe/Brussels"),
        }
    );
    assert_eq!(event.status, Status::Tentative);
    assert!(event.transparent);
    assert_eq!(event.sequence, 3);
    assert!(event.recurrence.is_empty());
    assert_eq!(event.recurrence_id, None);
    assert!(!event.is_all_day());
}

#[test]
fn names_and_parameters_are_read_in_any_case() {
    let event =
        event("uid:x\nsummary;language=nl:Overleg\ndtstart;tzid=Europe/Brussels:20240304T090000");
    assert_eq!(event.summary, "Overleg");
    assert_eq!(
        event.time,
        EventTime::Timed {
            start: reading(at(2024, 3, 4, 9, 0), "Europe/Brussels"),
            end: reading(at(2024, 3, 4, 9, 0), "Europe/Brussels"),
        }
    );
}

#[test]
fn whole_day_events_run_up_to_their_end_day() {
    let all_day = |lines| match event(lines).time {
        EventTime::AllDay { start, end } => (start, end),
        EventTime::Timed { .. } => panic!("expected whole days"),
    };
    let one = (date(2024, 5, 10), date(2024, 5, 11));
    assert_eq!(
        all_day("DTSTART;VALUE=DATE:20240510\nDTEND;VALUE=DATE:20240513").1,
        date(2024, 5, 13)
    );
    assert_eq!(all_day("DTSTART;VALUE=DATE:20240510"), one);
    // The value decides, not the parameter that feeds forget.
    assert_eq!(all_day("DTSTART:20240510"), one);
    assert_eq!(
        all_day("DTSTART;VALUE=DATE:20240510\nDURATION:P3D").1,
        date(2024, 5, 13)
    );
    assert_eq!(
        all_day("DTSTART;VALUE=DATE:20240510\nDURATION:PT36H").1,
        date(2024, 5, 11)
    );
    // An end on or before the start is a mistake: one day.
    assert_eq!(
        all_day("DTSTART;VALUE=DATE:20240510\nDTEND;VALUE=DATE:20240510"),
        one
    );
    assert_eq!(
        all_day("DTSTART;VALUE=DATE:20240510\nDTEND;VALUE=DATE:20240501"),
        one
    );
    assert_eq!(all_day("DTSTART;VALUE=DATE:20240510\nDURATION:PT0S"), one);
    assert_eq!(
        all_day("DTSTART;VALUE=DATE:20240510\nDTEND:20240512T000000Z").1,
        date(2024, 5, 12)
    );
}

#[test]
fn a_timed_event_ends_at_its_end_its_duration_or_its_start() {
    let floating = |local| ZonedTime {
        local,
        zone: ZoneRef::Floating,
    };
    let times = |lines| match event(lines).time {
        EventTime::Timed { start, end } => (start, end),
        EventTime::AllDay { .. } => panic!("expected a timed event"),
    };
    let nine = floating(at(2024, 3, 4, 9, 0));
    assert_eq!(
        times("DTSTART:20240304T090000\nDURATION:PT1H30M").1,
        floating(at(2024, 3, 4, 10, 30))
    );
    assert_eq!(
        times("DTSTART:20240304T090000"),
        (nine.clone(), nine.clone())
    );
    assert_eq!(
        times("DTSTART:20240304T090000\nDTEND:20240304T080000").1,
        nine
    );
    assert_eq!(times("DTSTART:20240304T090000\nDURATION:-PT1H").1, nine);
    assert_eq!(
        times("DTSTART:20240304T090000\nDTEND;VALUE=DATE:20240305").1,
        floating(at(2024, 3, 5, 0, 0))
    );
    // A flight: the end is in another zone and may read earlier.
    let (start, end) = times(
        "DTSTART;TZID=Europe/Brussels:20240304T100000\n\
         DTEND;TZID=America/New_York:20240304T093000",
    );
    assert_eq!(start, reading(at(2024, 3, 4, 10, 0), "Europe/Brussels"));
    assert_eq!(end, reading(at(2024, 3, 4, 9, 30), "America/New_York"));
    let (start, end) = times("DTSTART:20240304T090000Z\nDTEND:20240304T100000Z");
    assert_eq!(start.zone, ZoneRef::Utc);
    assert_eq!(end.local, at(2024, 3, 4, 10, 0));
}

#[test]
fn repeat_information_is_collected() {
    let event = event(
        "UID:weekly\n\
         DTSTART;TZID=Europe/Brussels:20240304T090000\n\
         RRULE:FREQ=WEEKLY;BYDAY=MO\n\
         EXDATE;TZID=Europe/Brussels:20240311T090000,20240318T090000\n\
         EXDATE:20240401T070000Z\n\
         EXDATE;VALUE=DATE:20240408\n\
         RDATE;TZID=Europe/Brussels:20240306T100000\n\
         RDATE;VALUE=PERIOD:20240307T080000Z/PT1H",
    );
    let recurrence = &event.recurrence;
    assert!(recurrence.rule.is_some());
    assert!(!recurrence.is_empty());
    assert_eq!(
        recurrence.excluded,
        [
            When::Time(reading(at(2024, 3, 11, 9, 0), "Europe/Brussels")),
            When::Time(reading(at(2024, 3, 18, 9, 0), "Europe/Brussels")),
            When::Time(ZonedTime {
                local: at(2024, 4, 1, 7, 0),
                zone: ZoneRef::Utc
            }),
            When::Day(date(2024, 4, 8)),
        ]
    );
    assert_eq!(recurrence.extra.len(), 2);
    assert_eq!(
        recurrence.extra[1],
        When::Time(ZonedTime {
            local: at(2024, 3, 7, 8, 0),
            zone: ZoneRef::Utc
        })
    );
}

#[test]
fn a_moved_occurrence_carries_the_start_it_replaces() {
    let moved = event(
        "UID:weekly\n\
         RECURRENCE-ID;TZID=Europe/Brussels:20240311T090000\n\
         DTSTART;TZID=Europe/Brussels:20240311T110000\n\
         STATUS:CANCELLED",
    );
    assert_eq!(
        moved.recurrence_id,
        Some(When::Time(reading(
            at(2024, 3, 11, 9, 0),
            "Europe/Brussels"
        )))
    );
    assert_eq!(moved.status, Status::Cancelled);
}

#[test]
fn a_rule_that_cannot_be_followed_leaves_a_single_event() {
    let feed = feed_with("UID:x\nDTSTART:20240304T090000\nRRULE:FREQ=HOURLY;INTERVAL=2");
    assert_eq!(feed.events.len(), 1);
    assert!(feed.events[0].recurrence.rule.is_none());
    assert_eq!(feed.rules_left_out, 1);
    assert_eq!(feed.skipped, 0);
}

#[test]
fn reminders_come_from_alarms() {
    let event = event(
        "UID:x\nDTSTART:20240304T090000\n\
         BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:-PT15M\nDESCRIPTION:Reminder\nEND:VALARM\n\
         BEGIN:VALARM\nACTION:AUDIO\nTRIGGER;RELATED=END:PT5M\nEND:VALARM\n\
         BEGIN:VALARM\nTRIGGER;VALUE=DATE-TIME:20240304T080000Z\nEND:VALARM\n\
         BEGIN:VALARM\nACTION:NONE\nTRIGGER;VALUE=DATE-TIME:19760401T005545Z\nEND:VALARM\n\
         BEGIN:VALARM\nACTION:EMAIL\nTRIGGER:-P1D\nEND:VALARM\n\
         BEGIN:VALARM\nACTION:DISPLAY\nTRIGGER:whenever\nEND:VALARM\n\
         SUMMARY:Na de alarmen",
    );
    assert_eq!(
        event.reminders,
        [
            Reminder::before_start(Span::minutes(15)),
            Reminder::Relative {
                offset: Span::minutes(5),
                from_end: true
            },
            Reminder::At(utc(2024, 3, 4, 8, 0)),
        ]
    );
    // The description of an alarm is not the event's.
    assert_eq!(event.description, "");
    assert_eq!(event.summary, "Na de alarmen");
}

#[test]
fn an_event_keeps_a_limited_number_of_reminders() {
    let alarms = "BEGIN:VALARM\nTRIGGER:-PT5M\nEND:VALARM\n".repeat(MAX_REMINDERS + 5);
    let event = event(&format!("DTSTART:20240304T090000\n{alarms}UID:x"));
    assert_eq!(event.reminders.len(), MAX_REMINDERS);
}

#[test]
fn long_texts_are_cut() {
    let event = event(&format!(
        "DTSTART:20240304\nSUMMARY:{}",
        "a".repeat(MAX_TITLE_CHARS * 2)
    ));
    assert_eq!(event.summary.chars().count(), MAX_TITLE_CHARS);
}

#[test]
fn events_without_a_usable_start_are_counted_and_left_out() {
    let feed = parse(
        b"BEGIN:VCALENDAR\n\
          BEGIN:VEVENT\nUID:no-start\nSUMMARY:Zonder begin\nEND:VEVENT\n\
          BEGIN:VEVENT\nUID:bad-start\nDTSTART:volgende week\nEND:VEVENT\n\
          BEGIN:VEVENT\nUID:bad-date\nDTSTART;VALUE=DATE:20240230\nEND:VEVENT\n\
          BEGIN:VEVENT\nUID:good\nDTSTART:20240304T090000\nEND:VEVENT\n\
          END:VCALENDAR\n",
    )
    .unwrap();
    assert_eq!(feed.skipped, 3);
    assert_eq!(feed.events.len(), 1);
    assert_eq!(feed.events[0].uid, "good");
}

#[test]
fn a_feed_cut_off_in_an_event_loses_only_that_event() {
    let feed = parse(
        b"BEGIN:VCALENDAR\r\n\
          BEGIN:VEVENT\r\nUID:whole\r\nDTSTART:20240304T090000\r\nEND:VEVENT\r\n\
          BEGIN:VEVENT\r\nUID:half\r\nDTSTART:20240305T0900",
    )
    .unwrap();
    assert_eq!(feed.events.len(), 1);
    assert_eq!(feed.skipped, 1);
}

#[test]
fn other_components_and_unknown_lines_are_ignored() {
    let feed = parse(
        b"BEGIN:VCALENDAR\n\
          VERSION:2.0\n\
          X-WR-CALNAME:Werk \\& priv\xC3\xA9\n\
          this line means nothing\n\
          BEGIN:VTODO\nUID:todo\nDTSTART:20240304T090000\nSUMMARY:Geen event\nEND:VTODO\n\
          BEGIN:VJOURNAL\nBEGIN:VEVENT\nUID:nested\nDTSTART:20240304\nEND:VEVENT\nEND:VJOURNAL\n\
          BEGIN:VEVENT\nUID:real\nX-CUSTOM;A=B:whatever\nATTENDEE;CN=Iemand:mailto:x@example.org\n\
          DTSTART:20240304T090000\nEND:VEVENT\n\
          END:VCALENDAR\n",
    )
    .unwrap();
    assert_eq!(feed.name.as_deref(), Some("Werk & priv\u{e9}"));
    assert_eq!(feed.events.len(), 1);
    assert_eq!(feed.events[0].uid, "real");
    assert_eq!(feed.skipped, 0);
}

#[test]
fn components_left_open_are_closed_by_the_end_around_them() {
    // The alarm is never closed; the end of the event closes both.
    let feed = parse(
        b"BEGIN:VCALENDAR\n\
          BEGIN:VEVENT\nUID:a\nDTSTART:20240304T090000\nBEGIN:VALARM\nTRIGGER:-PT5M\nEND:VEVENT\n\
          END:VTODO\n\
          BEGIN:VEVENT\nUID:b\nDTSTART:20240305T090000\nEND:VEVENT\n\
          END:VCALENDAR\n",
    )
    .unwrap();
    assert_eq!(feed.events.len(), 2);
    assert_eq!(feed.events[0].reminders.len(), 1);
    assert_eq!(feed.events[1].uid, "b");
}

#[test]
fn nesting_beyond_the_limit_is_ignored_without_losing_track() {
    let mut text = String::from("BEGIN:VCALENDAR\n");
    text.push_str(&"BEGIN:X-BOX\n".repeat(MAX_NESTING * 3));
    text.push_str("BEGIN:VEVENT\nUID:deep\nDTSTART:20240304\nEND:VEVENT\n");
    text.push_str(&"END:X-BOX\n".repeat(MAX_NESTING * 3));
    text.push_str("BEGIN:VEVENT\nUID:after\nDTSTART:20240304\nEND:VEVENT\nEND:VCALENDAR\n");
    let feed = parse(text.as_bytes()).unwrap();
    assert_eq!(feed.events.len(), 1);
    assert_eq!(feed.events[0].uid, "after");
}

#[test]
fn data_that_is_no_calendar_is_refused() {
    assert_eq!(parse(b""), Err(FeedError::NotACalendar));
    assert_eq!(
        parse(b"<!DOCTYPE html><html><body>Sign in</body></html>"),
        Err(FeedError::NotACalendar)
    );
    assert_eq!(
        parse(b"\x00\xFF\xFE garbage \x80"),
        Err(FeedError::NotACalendar)
    );
    // An empty calendar is a calendar.
    let empty = parse(b"BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n").unwrap();
    assert!(empty.events.is_empty());
    // Events without the calendar around them are still events.
    let bare = parse(b"BEGIN:VEVENT\nUID:x\nDTSTART:20240304\nEND:VEVENT\n").unwrap();
    assert_eq!(bare.events.len(), 1);
}

#[test]
fn a_feed_over_the_size_limit_is_refused_unread() {
    let huge = vec![b'x'; MAX_FEED_BYTES + 1];
    assert_eq!(parse(&huge), Err(FeedError::TooLarge));
}

#[test]
fn every_failure_has_a_sentence_in_both_languages() {
    for error in [FeedError::TooLarge, FeedError::NotACalendar] {
        for lang in Lang::ALL {
            assert!(!error.sentence(lang).is_empty());
        }
    }
    assert_ne!(
        FeedError::TooLarge.sentence(Lang::Nl),
        FeedError::NotACalendar.sentence(Lang::Nl)
    );
}
