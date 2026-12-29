//! What a day shows, what is going on now, the dots and the reminders.

use super::*;
use crate::calendar::date::Span;
use crate::calendar::testing::{BRUSSELS, date, events, utc, zones};

const DAYS: &str = "\
BEGIN:VEVENT\nSUMMARY:Lunch\nDTSTART;TZID=Europe/Brussels:20240305T120000\n\
DTEND;TZID=Europe/Brussels:20240305T130000\nEND:VEVENT\n\
BEGIN:VEVENT\nSUMMARY:Overleg\nDTSTART;TZID=Europe/Brussels:20240305T120000\n\
DTEND;TZID=Europe/Brussels:20240305T123000\nEND:VEVENT\n\
BEGIN:VEVENT\nSUMMARY:Verjaardag\nDTSTART;VALUE=DATE:20240305\nEND:VEVENT\n\
BEGIN:VEVENT\nSUMMARY:Stand-up\nDTSTART;TZID=Europe/Brussels:20240305T090000\n\
DTEND;TZID=Europe/Brussels:20240305T093000\nEND:VEVENT\n\
BEGIN:VEVENT\nSUMMARY:Reis\nDTSTART;VALUE=DATE:20240304\nDTEND;VALUE=DATE:20240307\nEND:VEVENT\n\
BEGIN:VEVENT\nSUMMARY:Nachtdienst\nDTSTART;TZID=Europe/Brussels:20240304T220000\n\
DTEND;TZID=Europe/Brussels:20240306T060000\nEND:VEVENT\n\
BEGIN:VEVENT\nSUMMARY:Tandarts\nDTSTART;TZID=Europe/Brussels:20240305T150000\n\
DTEND;TZID=Europe/Brussels:20240305T160000\nEND:VEVENT\n\
BEGIN:VEVENT\nSUMMARY:Sport\nDTSTART;TZID=Europe/Brussels:20240305T150000\n\
DTEND;TZID=Europe/Brussels:20240305T163000\nEND:VEVENT\n\
BEGIN:VEVENT\nSUMMARY:Eten\nDTSTART;TZID=Europe/Brussels:20240305T190000\nEND:VEVENT\n\
BEGIN:VEVENT\nSUMMARY:Feestdag\nDTSTART;VALUE=DATE:20240306\nEND:VEVENT";

/// The week of Monday 4 March 2024 for a viewer in Brussels, where clocks
/// are an hour ahead of UTC that week.
fn week(events: &[Event]) -> Agenda<'_> {
    let sources = [Source {
        calendar: CalendarId::Own,
        colour: 0,
        events,
        zones: None,
    }];
    Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 3, 4), 7)
}

fn parts(items: &[Item]) -> Vec<(String, DayPart)> {
    let named = |item: &Item| (item.entry.event.summary.clone(), item.part);
    items.iter().map(named).collect()
}

fn phase_of(items: &[Item], title: &str) -> Phase {
    let item = items.iter().find(|item| item.entry.event.summary == title);
    item.unwrap().phase
}

fn progress(phase: Phase) -> f32 {
    match phase {
        Phase::Current { progress } => progress,
        other => panic!("expected something going on, found {other:?}"),
    }
}

#[test]
fn a_day_shows_what_fills_it_first_and_then_the_times() {
    let events = events(DAYS);
    let agenda = week(&events);
    let now = utc(2024, 3, 1, 0, 0);
    let named = |title: &str, part| (title.to_owned(), part);
    assert_eq!(
        parts(&agenda.day(date(2024, 3, 5), now)),
        [
            named("Reis", DayPart::Middle),
            named("Nachtdienst", DayPart::Middle),
            named("Verjaardag", DayPart::Whole),
            named("Stand-up", DayPart::Whole),
            named("Lunch", DayPart::Whole),
            named("Overleg", DayPart::Whole),
            named("Tandarts", DayPart::Whole),
            named("Sport", DayPart::Whole),
            named("Eten", DayPart::Whole),
        ]
    );
    let tuesday = agenda.day(date(2024, 3, 5), now);
    let filling: Vec<bool> = tuesday.iter().map(Item::fills_day).collect();
    assert_eq!(
        filling,
        [true, true, true, false, false, false, false, false, false]
    );
}

#[test]
fn something_longer_is_on_every_day_it_covers() {
    let events = events(DAYS);
    let agenda = week(&events);
    let now = utc(2024, 3, 1, 0, 0);
    let named = |title: &str, part| (title.to_owned(), part);
    assert_eq!(
        parts(&agenda.day(date(2024, 3, 4), now)),
        [
            named("Reis", DayPart::First),
            named("Nachtdienst", DayPart::First)
        ]
    );
    // On its last morning the night shift stands before the other times.
    assert_eq!(
        parts(&agenda.day(date(2024, 3, 6), now)),
        [
            named("Reis", DayPart::Last),
            named("Feestdag", DayPart::Whole),
            named("Nachtdienst", DayPart::Last),
        ]
    );
    assert!(agenda.day(date(2024, 3, 7), now).is_empty());
    // Days outside the agenda show nothing.
    assert!(agenda.day(date(2024, 3, 3), now).is_empty());
    assert!(agenda.day(date(2024, 3, 11), now).is_empty());
}

#[test]
fn every_entry_is_past_going_on_next_or_later() {
    let events = events(DAYS);
    let agenda = week(&events);
    // A quarter past twelve on Tuesday in Brussels.
    let now = utc(2024, 3, 5, 11, 15);
    let tuesday = agenda.day(date(2024, 3, 5), now);
    assert_eq!(phase_of(&tuesday, "Stand-up"), Phase::Past);
    assert_eq!(progress(phase_of(&tuesday, "Lunch")), 0.25);
    assert_eq!(progress(phase_of(&tuesday, "Overleg")), 0.5);
    // Whole days and longer things run from their very start to their end.
    assert!((progress(phase_of(&tuesday, "Verjaardag")) - 12.25 / 24.0).abs() < 1e-6);
    assert!((progress(phase_of(&tuesday, "Reis")) - 36.25 / 72.0).abs() < 1e-6);
    assert!((progress(phase_of(&tuesday, "Nachtdienst")) - 14.25 / 32.0).abs() < 1e-6);
    // Two things start next at the same time; both count down.
    let in_a_while = Phase::Next {
        starts_in: Span::minutes(165),
    };
    assert_eq!(phase_of(&tuesday, "Tandarts"), in_a_while);
    assert_eq!(phase_of(&tuesday, "Sport"), in_a_while);
    assert_eq!(phase_of(&tuesday, "Eten"), Phase::Later);
    // A whole day to come is later, never next.
    let wednesday = agenda.day(date(2024, 3, 6), now);
    assert_eq!(phase_of(&wednesday, "Feestdag"), Phase::Later);
    assert_eq!(agenda.next(now).unwrap().event.summary, "Tandarts");
}

#[test]
fn the_edges_of_an_entry_belong_to_what_comes_after() {
    let events = events(DAYS);
    let agenda = week(&events);
    let tuesday = date(2024, 3, 5);
    let at_start = agenda.day(tuesday, utc(2024, 3, 5, 8, 0));
    assert_eq!(progress(phase_of(&at_start, "Stand-up")), 0.0);
    let at_end = agenda.day(tuesday, utc(2024, 3, 5, 8, 30));
    assert_eq!(phase_of(&at_end, "Stand-up"), Phase::Past);
    let just_before = agenda.day(tuesday, utc(2024, 3, 5, 7, 59));
    assert_eq!(
        phase_of(&just_before, "Stand-up"),
        Phase::Next {
            starts_in: Span::minutes(1)
        }
    );
    // Something without a length is past the moment it happens.
    let before = agenda.day(tuesday, utc(2024, 3, 5, 17, 59));
    assert!(matches!(phase_of(&before, "Eten"), Phase::Next { .. }));
    let then = agenda.day(tuesday, utc(2024, 3, 5, 18, 0));
    assert_eq!(phase_of(&then, "Eten"), Phase::Past);
    // After the last thing there is nothing next.
    assert!(agenda.next(utc(2024, 3, 5, 18, 0)).is_none());
    assert_eq!(
        agenda.next(utc(2024, 3, 1, 0, 0)).unwrap().event.summary,
        "Nachtdienst"
    );
}

#[test]
fn a_whole_day_is_as_long_as_the_day_is_for_the_viewer() {
    // 31 March 2024 has 23 hours in Brussels.
    let events = events("BEGIN:VEVENT\nSUMMARY:Zomertijd\nDTSTART;VALUE=DATE:20240331\nEND:VEVENT");
    let sources = [Source {
        calendar: CalendarId::Own,
        colour: 0,
        events: &events,
        zones: None,
    }];
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 3, 31), 1);
    // Noon, summer time: eleven hours into the day.
    let noon = agenda.day(date(2024, 3, 31), utc(2024, 3, 31, 10, 0));
    assert!((progress(noon[0].phase) - 11.0 / 23.0).abs() < 1e-6);
    assert_eq!(noon[0].part, DayPart::Whole);
}

#[test]
fn dots_tell_which_calendars_have_something_on() {
    let own = events(DAYS);
    let work = events(
        "BEGIN:VEVENT\nDTSTART;TZID=Europe/Brussels:20240305T100000\nEND:VEVENT\n\
         BEGIN:VEVENT\nDTSTART;TZID=Europe/Brussels:20240305T110000\nEND:VEVENT\n\
         BEGIN:VEVENT\nDTSTART;TZID=Europe/Brussels:20240308T233000\n\
         DTEND;TZID=Europe/Brussels:20240309T000000\nEND:VEVENT\n\
         BEGIN:VEVENT\nDTSTART;VALUE=DATE:20240310\nDTEND;VALUE=DATE:20240312\nEND:VEVENT",
    );
    let sources = [
        Source {
            calendar: CalendarId::Subscribed(2),
            colour: 3,
            events: &work,
            zones: None,
        },
        Source {
            calendar: CalendarId::Own,
            colour: 0,
            events: &own,
            zones: None,
        },
    ];
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 3, 4), 7);
    let colours: Vec<Vec<u8>> = agenda.dots().into_iter().map(|dots| dots.colours).collect();
    assert_eq!(
        colours,
        [
            vec![0],
            // In the order things start that day; each calendar once.
            vec![0, 3],
            vec![0],
            vec![],
            // Ending at midnight leaves no dot on the next day.
            vec![3],
            vec![],
            vec![3],
        ]
    );
}

#[test]
fn reminders_are_due_around_their_entries() {
    let events = events(
        "BEGIN:VEVENT\nSUMMARY:Stand-up\nDTSTART;TZID=Europe/Brussels:20240304T090000\n\
         DTEND;TZID=Europe/Brussels:20240304T093000\nRRULE:FREQ=DAILY;COUNT=3\n\
         BEGIN:VALARM\nTRIGGER:-PT10M\nEND:VALARM\n\
         BEGIN:VALARM\nTRIGGER;VALUE=DATE-TIME:20240304T060000Z\nEND:VALARM\nEND:VEVENT\n\
         BEGIN:VEVENT\nSUMMARY:Was\nDTSTART;TZID=Europe/Brussels:20240304T140000\n\
         DTEND;TZID=Europe/Brussels:20240304T150000\n\
         BEGIN:VALARM\nTRIGGER;RELATED=END:PT5M\nEND:VALARM\nEND:VEVENT\n\
         BEGIN:VEVENT\nSUMMARY:Verjaardag\nDTSTART;VALUE=DATE:20240305\n\
         BEGIN:VALARM\nTRIGGER:PT9H\nEND:VALARM\n\
         BEGIN:VALARM\nTRIGGER:-PT4H\nEND:VALARM\nEND:VEVENT",
    );
    let agenda = week(&events);
    let due = |from, until| -> Vec<(Timestamp, String)> {
        let due = agenda.reminders(from, until);
        due.iter()
            .map(|due| (due.at, due.entry.event.summary.clone()))
            .collect()
    };
    let named = |at, title: &str| (at, title.to_owned());
    assert_eq!(
        due(utc(2024, 3, 4, 0, 0), utc(2024, 3, 7, 0, 0)),
        [
            // Set for a fixed instant: once, not with every occurrence.
            named(utc(2024, 3, 4, 6, 0), "Stand-up"),
            named(utc(2024, 3, 4, 7, 50), "Stand-up"),
            named(utc(2024, 3, 4, 14, 5), "Was"),
            // Four hours before the day starts in Brussels.
            named(utc(2024, 3, 4, 19, 0), "Verjaardag"),
            named(utc(2024, 3, 5, 7, 50), "Stand-up"),
            // Nine in the morning on the day itself.
            named(utc(2024, 3, 5, 8, 0), "Verjaardag"),
            named(utc(2024, 3, 6, 7, 50), "Stand-up"),
        ]
    );
    // From an instant up to, not including, another.
    assert_eq!(due(utc(2024, 3, 4, 7, 50), utc(2024, 3, 4, 14, 5)).len(), 1);
    assert_eq!(due(utc(2024, 3, 4, 7, 51), utc(2024, 3, 4, 14, 6)).len(), 1);
    assert!(due(utc(2024, 3, 4, 7, 51), utc(2024, 3, 4, 14, 5)).is_empty());
    assert!(due(utc(2024, 3, 6, 0, 0), utc(2024, 3, 4, 0, 0)).is_empty());
}
