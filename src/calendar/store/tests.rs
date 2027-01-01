use super::*;
use crate::calendar::agenda::Agenda;
use crate::calendar::date::{Span, Timestamp};
use crate::calendar::event::{ZoneRef, ZonedTime};
use crate::calendar::ical;
use crate::calendar::limits::{MAX_REMINDERS, MAX_RULE_LIST, MAX_TITLE_CHARS};
use crate::calendar::rrule::Frequency;
use crate::calendar::testing::{BRUSSELS, at, date, utc, zones};

mod linked;

fn in_brussels(day: u8, hour: u8, minute: u8) -> ZonedTime {
    ZonedTime {
        local: at(2024, 3, day, hour, minute),
        zone: ZoneRef::Named(BRUSSELS.to_owned()),
    }
}

/// A draft for an hour on a day of March 2024, in Brussels.
fn hour(summary: &str, day: u8, from: u8) -> Draft {
    let time = EventTime::Timed {
        start: in_brussels(day, from, 0),
        end: in_brussels(day, from + 1, 0),
    };
    Draft::new(summary, time)
}

fn titles(store: &Store) -> Vec<&str> {
    let events = store.own_events().iter();
    events.map(|event| event.summary.as_str()).collect()
}

#[test]
fn an_event_is_created_from_what_the_user_entered() {
    let mut store = Store::new();
    let mut draft = hour("  Tandarts\tcontrole\n ", 5, 14);
    draft.location = " Kouter 1 ".to_owned();
    draft.description = "\nKaart meenemen\nen op tijd zijn\u{7}\n".to_owned();
    draft.reminders = vec![Reminder::before_start(Span::minutes(30))];
    let event = store.create(draft.clone()).unwrap().clone();
    assert_eq!(event.summary, "Tandarts controle");
    assert_eq!(event.location, "Kouter 1");
    assert_eq!(event.description, "Kaart meenemen\nen op tijd zijn");
    assert_eq!(event.time, draft.time);
    assert_eq!(event.reminders, draft.reminders);
    assert_eq!(event.sequence, 0);
    assert!(event.recurrence.is_empty());
    assert_eq!(store.event(&event.uid), Some(&event));
    assert_eq!(store.own_events().len(), 1);
}

#[test]
fn every_event_gets_its_own_identifier() {
    let mut store = Store::new();
    let first = store.create(hour("Een", 5, 9)).unwrap().uid.clone();
    let second = store.create(hour("Twee", 5, 10)).unwrap().uid.clone();
    assert_ne!(first, second);
    // Not even the identifier of an event that is gone comes back.
    store.delete(&second).unwrap();
    let third = store.create(hour("Drie", 5, 11)).unwrap().uid.clone();
    assert!(![first.clone(), second.clone()].contains(&third));

    // Nor after saving and loading, whatever number was saved.
    let saved = store.own_events().to_vec();
    let mut loaded = Store::from_parts(saved.clone(), store.serial(), Vec::new());
    assert_eq!(loaded, store);
    let fourth = loaded.create(hour("Vier", 5, 12)).unwrap().uid.clone();
    assert!(![first.clone(), second, third.clone()].contains(&fourth));
    let mut loaded = Store::from_parts(saved, 0, Vec::new());
    let fifth = loaded.create(hour("Vijf", 5, 12)).unwrap().uid.clone();
    assert!(![first, third].contains(&fifth));
}

#[test]
fn an_edit_changes_the_event_and_keeps_its_identifier() {
    let mut store = Store::new();
    let uid = store.create(hour("Overleg", 5, 9)).unwrap().uid.clone();
    let mut draft = Draft::of(store.event(&uid).unwrap());
    assert_eq!(draft, hour("Overleg", 5, 9));
    draft.summary = "Teamoverleg".to_owned();
    draft.rule = Some(Rule::new(Frequency::Weekly));
    let event = store.edit(&uid, draft).unwrap();
    assert_eq!(event.uid, uid);
    assert_eq!(event.summary, "Teamoverleg");
    assert_eq!(event.sequence, 1);
    assert!(event.recurrence.rule.is_some());
    assert_eq!(titles(&store), ["Teamoverleg"]);
    assert_eq!(
        store.edit("nobody", hour("X", 5, 9)).unwrap_err(),
        StoreError::UnknownEvent
    );
}

#[test]
fn an_end_before_the_start_is_refused() {
    let mut store = Store::new();
    let backwards = EventTime::Timed {
        start: in_brussels(5, 10, 0),
        end: in_brussels(5, 9, 0),
    };
    let no_days = EventTime::AllDay {
        start: date(2024, 3, 5),
        end: date(2024, 3, 5),
    };
    for time in [backwards.clone(), no_days] {
        let refused = store.create(Draft::new("Fout", time)).unwrap_err();
        assert_eq!(refused, StoreError::EndBeforeStart);
    }
    assert!(store.own_events().is_empty());
    // A refused edit leaves the event as it was.
    let uid = store.create(hour("Goed", 5, 9)).unwrap().uid.clone();
    let before = store.event(&uid).unwrap().clone();
    let refused = store.edit(&uid, Draft::new("Fout", backwards));
    assert_eq!(refused.unwrap_err(), StoreError::EndBeforeStart);
    assert_eq!(store.event(&uid), Some(&before));

    // Things that are fine: no length, and a flight that lands earlier on
    // the clock than it left.
    let moment = EventTime::Timed {
        start: in_brussels(5, 9, 0),
        end: in_brussels(5, 9, 0),
    };
    let mut lands = in_brussels(5, 8, 30);
    lands.zone = ZoneRef::Named("America/New_York".to_owned());
    let flight = EventTime::Timed {
        start: in_brussels(5, 10, 0),
        end: lands,
    };
    let one_day = EventTime::AllDay {
        start: date(2024, 3, 5),
        end: date(2024, 3, 6),
    };
    for time in [moment, flight, one_day] {
        assert!(store.create(Draft::new("Goed", time)).is_ok());
    }
}

#[test]
fn what_the_user_enters_is_kept_within_bounds() {
    let mut store = Store::new();
    let mut draft = hour(&"a".repeat(MAX_TITLE_CHARS * 2), 5, 9);
    let mut rule = Rule::new(Frequency::Monthly);
    rule.interval = 0;
    rule.by_month_day = vec![1; 500];
    draft.rule = Some(rule);
    draft.reminders = vec![Reminder::before_start(Span::minutes(5)); 100];
    let event = store.create(draft).unwrap();
    assert_eq!(event.summary.chars().count(), MAX_TITLE_CHARS);
    let rule = event.recurrence.rule.as_ref().unwrap();
    assert_eq!(rule.interval, 1);
    assert_eq!(rule.by_month_day.len(), MAX_RULE_LIST);
    assert_eq!(event.reminders.len(), MAX_REMINDERS);

    let full = vec![event.clone(); MAX_EVENTS];
    let mut store = Store::from_parts(full, 0, Vec::new());
    assert_eq!(
        store.create(hour("Nog een", 5, 9)).unwrap_err(),
        StoreError::TooManyEvents
    );
}

/// A store with a stand-up every day from Monday 4 March 2024 and a lunch
/// on the Tuesday, and the identifier of the stand-up.
fn with_a_daily() -> (Store, String) {
    let mut store = Store::new();
    let mut daily = hour("Stand-up", 4, 9);
    daily.rule = Some(Rule::new(Frequency::Daily));
    let uid = store.create(daily).unwrap().uid.clone();
    store.create(hour("Lunch", 5, 12)).unwrap();
    (store, uid)
}

#[test]
fn one_occurrence_can_be_skipped() {
    let (mut store, uid) = with_a_daily();
    let tuesday = When::Time(in_brussels(5, 9, 0));
    store.skip(&uid, tuesday.clone()).unwrap();
    store.skip(&uid, tuesday.clone()).unwrap();
    let event = store.event(&uid).unwrap();
    assert_eq!(event.recurrence.excluded, std::slice::from_ref(&tuesday));
    assert_eq!(event.sequence, 1);
    assert_eq!(
        store.skip("nobody", tuesday).unwrap_err(),
        StoreError::UnknownEvent
    );

    let sources = store.sources();
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 3, 4), 3);
    let starts: Vec<Timestamp> = agenda.entries().iter().map(|entry| entry.start).collect();
    assert_eq!(
        starts,
        [
            utc(2024, 3, 4, 8, 0),
            utc(2024, 3, 5, 11, 0),
            utc(2024, 3, 6, 8, 0)
        ]
    );

    // The skipped day stays skipped through an edit of the title, and
    // comes back when the event moves.
    let mut draft = Draft::of(store.event(&uid).unwrap());
    draft.summary = "Dagstart".to_owned();
    assert_eq!(
        store
            .edit(&uid, draft.clone())
            .unwrap()
            .recurrence
            .excluded
            .len(),
        1
    );
    draft.time = hour("", 4, 10).time;
    assert!(
        store
            .edit(&uid, draft)
            .unwrap()
            .recurrence
            .excluded
            .is_empty()
    );
}

#[test]
fn deleting_removes_the_whole_event() {
    let (mut store, uid) = with_a_daily();
    assert_eq!(store.delete(&uid).unwrap().summary, "Stand-up");
    assert_eq!(store.delete(&uid).unwrap_err(), StoreError::UnknownEvent);
    assert_eq!(titles(&store), ["Lunch"]);
    assert!(store.event(&uid).is_none());
}

#[test]
fn what_was_deleted_or_skipped_can_be_put_back() {
    let (mut store, uid) = with_a_daily();
    let deleted = store.delete(&uid).unwrap();
    store.restore(deleted.clone()).unwrap();
    assert_eq!(store.event(&uid), Some(&deleted));
    let start = When::Time(in_brussels(5, 9, 0));
    store.skip(&uid, start).unwrap();
    assert_ne!(store.event(&uid), Some(&deleted));
    store.restore(deleted.clone()).unwrap();
    let event = store.event(&uid).unwrap();
    assert_eq!(event.recurrence, deleted.recurrence);
    // Every change is a newer version, also the way back.
    assert!(event.sequence > deleted.sequence + 1);
    // The event that is put back never shares its name with a new one.
    let new = store.create(hour("Nieuw", 6, 9)).unwrap().uid.clone();
    assert_ne!(new, uid);
}

#[test]
fn what_people_wrote_stays_out_of_debug_output() {
    let mut store = Store::new();
    let mut draft = hour("Geheim overleg", 5, 9);
    draft.location = "Achterkamer".to_owned();
    draft.description = "Niemand mag dit weten".to_owned();
    let drafted = format!("{draft:?}");
    store.create(draft).unwrap();
    let work = store.subscribe("Priveagenda", 2).unwrap();
    let feed = ical::parse(FEED.as_bytes()).unwrap();
    let parsed = format!("{feed:?}");
    store.refresh(work, feed).unwrap();
    let sources = store.sources();
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 3, 4), 7);
    let shown = format!("{store:?} {:?} {drafted} {parsed}", agenda.entries());
    for written in [
        "Geheim",
        "Achterkamer",
        "Niemand",
        "Priveagenda",
        "Werk",
        "Stand-up",
        "Retro",
        "notch-",
    ] {
        assert!(!shown.contains(written), "{written}");
    }
    // What is left is still worth reading.
    assert!(shown.contains("Timed"));
    assert!(shown.contains("Subscribed"));
}

const FEED: &str = "BEGIN:VCALENDAR\nX-WR-CALNAME:Werk\n\
    BEGIN:VEVENT\nUID:a\nSUMMARY:Stand-up\nDTSTART;TZID=Europe/Brussels:20240305T090000\nEND:VEVENT\n\
    BEGIN:VEVENT\nUID:b\nSUMMARY:Retro\nDTSTART;TZID=Europe/Brussels:20240306T150000\nEND:VEVENT\n\
    END:VCALENDAR\n";

#[test]
fn calendars_are_subscribed_to_filled_and_removed() {
    let mut store = Store::new();
    let work = store.subscribe("", 3).unwrap();
    let sport = store.subscribe(" Sport\nclub ", 5).unwrap();
    assert_ne!(work, sport);
    assert_eq!(store.subscriptions()[1].name, "Sport club");
    assert!(store.subscriptions()[0].events.is_empty());

    // A calendar without a name takes the one its feed gives.
    store
        .refresh(work, ical::parse(FEED.as_bytes()).unwrap())
        .unwrap();
    assert_eq!(store.subscriptions()[0].name, "Werk");
    assert_eq!(store.subscriptions()[0].events.len(), 2);
    store.rename(work, "Kantoor").unwrap();
    store.recolour(work, 6).unwrap();
    // A refresh replaces the events and keeps the user's name and colour.
    let fewer = FEED.replace("UID:b", "UID:b\nSTATUS:CANCELLED");
    store
        .refresh(work, ical::parse(fewer.as_bytes()).unwrap())
        .unwrap();
    let calendar = &store.subscriptions()[0];
    assert_eq!((calendar.name.as_str(), calendar.colour), ("Kantoor", 6));
    assert_eq!(calendar.events.len(), 2);

    assert_eq!(store.unsubscribe(sport).unwrap().name, "Sport club");
    assert_eq!(store.subscriptions().len(), 1);
    for gone in [
        store.unsubscribe(sport).map(|_| ()),
        store.rename(sport, "X"),
        store.recolour(sport, 1),
        store.refresh(sport, ical::Feed::default()),
    ] {
        assert_eq!(gone.unwrap_err(), StoreError::UnknownCalendar);
    }
    // A new calendar never takes the number of one that still exists.
    assert_ne!(store.subscribe("Nieuw", 1).unwrap(), work);
}

#[test]
fn there_is_a_limit_to_the_calendars() {
    let mut store = Store::new();
    for number in 0..MAX_CALENDARS {
        assert!(store.subscribe(&format!("Agenda {number}"), 1).is_ok());
    }
    assert_eq!(
        store.subscribe("Te veel", 1).unwrap_err(),
        StoreError::TooManyCalendars
    );
    let ids: std::collections::HashSet<u32> = store
        .subscriptions()
        .iter()
        .map(|calendar| calendar.id)
        .collect();
    assert_eq!(ids.len(), MAX_CALENDARS);
}

#[test]
fn the_agenda_takes_every_calendar_in() {
    let mut store = Store::new();
    store.create(hour("Lunch", 5, 12)).unwrap();
    let work = store.subscribe("Werk", 4).unwrap();
    store
        .refresh(work, ical::parse(FEED.as_bytes()).unwrap())
        .unwrap();

    let sources = store.sources();
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0].calendar, CalendarId::Own);
    let agenda = Agenda::build(&sources, &zones(), BRUSSELS, date(2024, 3, 4), 7);
    let shown: Vec<(&str, CalendarId, u8)> = agenda
        .entries()
        .iter()
        .map(|entry| (entry.event.summary.as_str(), entry.calendar, entry.colour))
        .collect();
    assert_eq!(
        shown,
        [
            ("Stand-up", CalendarId::Subscribed(work), 4),
            ("Lunch", CalendarId::Own, OWN_COLOUR),
            ("Retro", CalendarId::Subscribed(work), 4),
        ]
    );
}

#[test]
fn every_failure_has_a_sentence_in_both_languages() {
    let errors = [
        StoreError::UnknownEvent,
        StoreError::UnknownCalendar,
        StoreError::EndBeforeStart,
        StoreError::TooManyEvents,
        StoreError::TooManyCalendars,
    ];
    let mut sentences = std::collections::HashSet::new();
    for error in errors {
        for lang in Lang::ALL {
            assert!(sentences.insert(error.sentence(lang)));
        }
    }
}
