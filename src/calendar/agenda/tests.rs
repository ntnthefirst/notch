//! Building an agenda: which calendars, whose clock, which zones.

use super::*;
use crate::calendar::date::Weekday;
use crate::calendar::ical;
use crate::calendar::limits::MAX_AGENDA_DAYS;
use crate::calendar::testing::{BRUSSELS, NEW_YORK, at, date, events, utc, zones};

fn source(events: &[Event], calendar: CalendarId, colour: u8) -> Source<'_> {
    Source {
        calendar,
        colour,
        events,
        zones: None,
    }
}

fn titles<'a>(agenda: &'a Agenda) -> Vec<&'a str> {
    let entries = agenda.entries().iter();
    entries.map(|entry| entry.event.summary.as_str()).collect()
}

#[test]
fn calendars_are_merged_in_the_order_things_start() {
    let own = events(
        "BEGIN:VEVENT\nSUMMARY:Lunch\nDTSTART;TZID=Europe/Brussels:20240305T120000\nEND:VEVENT\n\
         BEGIN:VEVENT\nSUMMARY:Verjaardag\nDTSTART;VALUE=DATE:20240305\nEND:VEVENT",
    );
    let work = events(
        "BEGIN:VEVENT\nSUMMARY:Stand-up\nDTSTART;TZID=Europe/Brussels:20240305T090000\nEND:VEVENT\n\
         BEGIN:VEVENT\nSUMMARY:Middernacht\nDTSTART;TZID=Europe/Brussels:20240305T000000\nEND:VEVENT\n\
         BEGIN:VEVENT\nSUMMARY:Gisteren\nDTSTART;TZID=Europe/Brussels:20240304T170000\nEND:VEVENT",
    );
    let sources = [
        source(&own, CalendarId::Own, 0),
        source(&work, CalendarId::Subscribed(7), 3),
    ];
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 3, 4), 7);
    assert_eq!(
        titles(&agenda),
        ["Gisteren", "Verjaardag", "Middernacht", "Stand-up", "Lunch"]
    );
    let stand_up = &agenda.entries()[3];
    assert_eq!(stand_up.calendar, CalendarId::Subscribed(7));
    assert_eq!(stand_up.colour, 3);
    assert_eq!(agenda.entries()[4].calendar, CalendarId::Own);
    assert_eq!(agenda.first_day(), date(2024, 3, 4));
    assert_eq!(agenda.day_count(), 7);
}

#[test]
fn times_are_given_on_the_viewers_clock() {
    let events = events(
        "BEGIN:VEVENT\nSUMMARY:Call\nDTSTART;TZID=America/New_York:20240305T170000\n\
         DTEND;TZID=America/New_York:20240305T183000\nEND:VEVENT\n\
         BEGIN:VEVENT\nSUMMARY:Vrij\nDTSTART;VALUE=DATE:20240306\nDTEND;VALUE=DATE:20240308\nEND:VEVENT",
    );
    let sources = [source(&events, CalendarId::Own, 0)];
    let zones = zones();

    let agenda = Agenda::build(&sources, &zones, BRUSSELS, date(2024, 3, 4), 7);
    let call = &agenda.entries()[0];
    assert!(!call.all_day);
    assert_eq!(
        (call.start, call.end),
        (utc(2024, 3, 5, 22, 0), utc(2024, 3, 5, 23, 30))
    );
    assert_eq!(call.local_start, at(2024, 3, 5, 23, 0));
    // It ends the next day for a viewer in Brussels.
    assert_eq!(call.local_end, at(2024, 3, 6, 0, 30));
    let free = &agenda.entries()[1];
    assert!(free.all_day);
    assert_eq!(
        (free.local_start, free.local_end),
        (at(2024, 3, 6, 0, 0), at(2024, 3, 8, 0, 0))
    );
    assert_eq!(
        (free.start, free.end),
        (utc(2024, 3, 5, 23, 0), utc(2024, 3, 7, 23, 0))
    );

    let agenda = Agenda::build(&sources, &zones, NEW_YORK, date(2024, 3, 4), 7);
    let call = &agenda.entries()[0];
    assert_eq!(
        (call.local_start, call.local_end),
        (at(2024, 3, 5, 17, 0), at(2024, 3, 5, 18, 30))
    );
    // The same days off, which start five hours into the day in UTC.
    let free = &agenda.entries()[1];
    assert_eq!(
        (free.local_start, free.local_end),
        (at(2024, 3, 6, 0, 0), at(2024, 3, 8, 0, 0))
    );
    assert_eq!(
        (free.start, free.end),
        (utc(2024, 3, 6, 5, 0), utc(2024, 3, 8, 5, 0))
    );
}

const OWN_ZONES: &str = "BEGIN:VCALENDAR
BEGIN:VTIMEZONE
TZID:Customized Time Zone
BEGIN:STANDARD
DTSTART:16010101T000000
TZOFFSETFROM:+0530
TZOFFSETTO:+0530
END:STANDARD
END:VTIMEZONE
BEGIN:VTIMEZONE
TZID:Europe/Brussels
BEGIN:STANDARD
DTSTART:16010101T000000
TZOFFSETFROM:-0800
TZOFFSETTO:-0800
END:STANDARD
END:VTIMEZONE
BEGIN:VEVENT
SUMMARY:Eigen zone
DTSTART;TZID=Customized Time Zone:20240305T143000
END:VEVENT
BEGIN:VEVENT
SUMMARY:Bekende zone
DTSTART;TZID=Europe/Brussels:20240305T100000
END:VEVENT
BEGIN:VEVENT
SUMMARY:Verschuiving
DTSTART;TZID=UTC+2:20240305T130000
END:VEVENT
BEGIN:VEVENT
SUMMARY:Onbekend
DTSTART;TZID=Mars/Olympus:20240305T150000
END:VEVENT
END:VCALENDAR
";

#[test]
fn a_calendar_brings_its_own_zones_for_names_the_system_lacks() {
    let feed = ical::parse(OWN_ZONES.as_bytes()).unwrap();
    assert_eq!(feed.zones.len(), 2);
    let sources = [Source {
        calendar: CalendarId::Subscribed(1),
        colour: 1,
        events: &feed.events,
        zones: Some(&feed.zones),
    }];
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 3, 5), 1);
    let shown: Vec<(&str, DateTime)> = agenda
        .entries()
        .iter()
        .map(|entry| (entry.event.summary.as_str(), entry.local_start))
        .collect();
    assert_eq!(
        shown,
        [
            // 14:30 at +05:30 is 09:00 UTC.
            ("Eigen zone", at(2024, 3, 5, 10, 0)),
            // What the system knows wins from what the feed claims.
            ("Bekende zone", at(2024, 3, 5, 10, 0)),
            ("Verschuiving", at(2024, 3, 5, 12, 0)),
            // A zone nobody knows is read as the viewer's.
            ("Onbekend", at(2024, 3, 5, 15, 0)),
        ]
    );
    // Without the feed's zones the first is read as the viewer's too.
    let sources = [source(&feed.events, CalendarId::Subscribed(1), 1)];
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 3, 5), 1);
    assert_eq!(agenda.entries()[2].local_start, at(2024, 3, 5, 14, 30));
}

#[test]
fn an_agenda_is_never_longer_than_the_limit() {
    let events = events(
        "BEGIN:VEVENT\nDTSTART;TZID=Europe/Brussels:20240101T090000\nRRULE:FREQ=DAILY\nEND:VEVENT",
    );
    let sources = [source(&events, CalendarId::Own, 0)];
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 1, 1), u32::MAX);
    assert_eq!(agenda.day_count(), MAX_AGENDA_DAYS as usize);
    assert_eq!(agenda.entries().len(), MAX_AGENDA_DAYS as usize);
    let empty = Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 1, 1), 0);
    assert_eq!(empty.day_count(), 0);
    assert!(empty.entries().is_empty());
    assert!(empty.dots().is_empty());
    assert!(
        empty
            .day(date(2024, 1, 1), utc(2024, 1, 1, 12, 0))
            .is_empty()
    );
    assert_eq!(empty.day_at(utc(2024, 1, 1, 12, 0)), None);
}

#[test]
fn an_instant_falls_on_a_day_of_the_viewer() {
    let zones = zones();
    // A week with the day the clocks go forward in Brussels in it.
    let agenda = Agenda::build(&[], &zones, BRUSSELS, date(2024, 3, 25), 7);
    assert_eq!(agenda.day_at(utc(2024, 3, 24, 22, 59)), None);
    assert_eq!(
        agenda.day_at(utc(2024, 3, 24, 23, 0)),
        Some(date(2024, 3, 25))
    );
    assert_eq!(
        agenda.day_at(utc(2024, 3, 30, 22, 59)),
        Some(date(2024, 3, 30))
    );
    assert_eq!(
        agenda.day_at(utc(2024, 3, 30, 23, 0)),
        Some(date(2024, 3, 31))
    );
    // That Sunday has 23 hours: it ends at 22:00 UTC.
    assert_eq!(
        agenda.day_at(utc(2024, 3, 31, 21, 59)),
        Some(date(2024, 3, 31))
    );
    assert_eq!(agenda.day_at(utc(2024, 3, 31, 22, 0)), None);

    let agenda = Agenda::build(&[], &zones, NEW_YORK, date(2024, 3, 25), 7);
    assert_eq!(agenda.day_at(utc(2024, 3, 25, 3, 59)), None);
    assert_eq!(
        agenda.day_at(utc(2024, 3, 25, 4, 0)),
        Some(date(2024, 3, 25))
    );
}

#[test]
fn a_week_of_the_agenda_starts_on_monday() {
    let events = events(
        "BEGIN:VEVENT\nDTSTART;TZID=Europe/Brussels:20240310T100000\nEND:VEVENT\n\
         BEGIN:VEVENT\nDTSTART;TZID=Europe/Brussels:20240311T100000\nEND:VEVENT",
    );
    let sources = [source(&events, CalendarId::Own, 0)];
    // Thursday 7 March 2024: its week runs from Monday the 4th to Sunday
    // the 10th.
    let monday = date(2024, 3, 7).week_start();
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, monday, 7);
    let dots = agenda.dots();
    assert_eq!(dots.len(), 7);
    assert_eq!(dots[0].day, date(2024, 3, 4));
    assert_eq!(dots[0].day.weekday(), Weekday::Monday);
    assert_eq!(dots[6].day, date(2024, 3, 10));
    assert_eq!(dots[6].day.weekday(), Weekday::Sunday);
    // Sunday belongs to this week; the Monday after it does not.
    assert_eq!(dots[6].colours, [0]);
    assert_eq!(agenda.entries().len(), 1);
}
