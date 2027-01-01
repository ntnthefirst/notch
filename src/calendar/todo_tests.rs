//! To-dos from the typed line to the disk and the marks under a day.

use std::fs;
use std::sync::Arc;

use super::agenda::Agenda;
use super::entry::{self, Context, DateOrder};
use super::event::{EventTime, Task, ZoneRef};
use super::saved;
use super::store::Store;
use super::testing::{BRUSSELS, at, date, zones};
use super::{ical, write};
use crate::storage::testing::TestDir;

fn context() -> Context {
    Context {
        now: at(2026, 11, 10, 10, 56),
        zone: ZoneRef::Named(BRUSSELS.to_owned()),
        order: DateOrder::DayMonthYear,
    }
}

fn store(lines: &[&str]) -> Store {
    let mut store = Store::new();
    for line in lines {
        store.create(entry::read(line, &context()).draft).unwrap();
    }
    store
}

#[test]
fn a_first_word_makes_a_line_a_to_do() {
    for line in [
        "todo kaas kopen vrijdag",
        "Taak: kaas kopen vrijdag",
        "to do kaas kopen vrijdag",
        "to-do kaas kopen vrijdag",
    ] {
        let draft = entry::read(line, &context()).draft;
        assert_eq!(draft.task, Some(Task::Open), "{line}");
        assert_eq!(draft.summary, "kaas kopen", "{line}");
        let (start, end) = (date(2026, 11, 13), date(2026, 11, 14));
        assert_eq!(draft.time, EventTime::AllDay { start, end }, "{line}");
    }
    for line in ["todos opruimen", "taakverdeling morgen", "kaas todo"] {
        assert_eq!(entry::read(line, &context()).draft.task, None, "{line}");
    }
}

#[test]
fn a_to_do_has_one_moment_and_does_not_repeat() {
    let draft = entry::read("taak elke maandag 14u-15u bellen", &context()).draft;
    assert!(draft.rule.is_none());
    let EventTime::Timed { start, end } = draft.time else {
        panic!("it has a time");
    };
    assert_eq!(start, end);
    assert!(draft.summary.contains("elke"), "{}", draft.summary);
    let as_event = entry::read_as("taak bellen", &context(), Some(false)).draft;
    assert_eq!((as_event.task, as_event.summary.as_str()), (None, "bellen"));
    let as_task = entry::read_as("bellen", &context(), Some(true)).draft;
    assert_eq!(as_task.task, Some(Task::Open));
}

#[test]
fn ticking_goes_there_and_back() {
    let mut store = store(&["taak bellen", "morgen 9u tandarts"]);
    let (task, event) = (store.own_events()[0].uid.clone(), &store.own_events()[1]);
    let event = event.uid.clone();
    store.tick(&task).unwrap();
    assert_eq!(store.own_events()[0].task, Some(Task::Done));
    store.tick(&task).unwrap();
    assert_eq!(store.own_events()[0].task, Some(Task::Open));
    assert!(store.tick(&event).is_err());
}

#[test]
fn to_dos_are_kept_in_a_file_of_their_own() {
    let folder = TestDir::new("todos");
    let dir = folder.data_dir();
    let mut kept = store(&["taak bellen vrijdag", "taak post 14u", "morgen 9u tandarts"]);
    let first = kept.own_events()[0].uid.clone();
    kept.tick(&first).unwrap();
    let stamp = super::date::Timestamp::from_unix_seconds(0);
    saved::save_own(&dir, &kept, stamp).unwrap();
    saved::save_list(&dir, &kept, &saved::Links::new()).unwrap();
    // A version from before to-dos reads this file and no other.
    let own = fs::read(dir.path("calendar/own.ics").unwrap()).unwrap();
    assert_eq!(ical::parse(&own).unwrap().events.len(), 1);
    assert!(!String::from_utf8_lossy(&own).contains("VTODO"));
    let loaded = saved::load(&dir);
    assert!(loaded.problems.is_empty());
    assert_eq!(loaded.store.serial(), kept.serial());
    for event in kept.own_events() {
        assert_eq!(loaded.store.event(&event.uid), Some(event));
    }
}

#[test]
fn a_feed_with_to_dos_shows_those_that_are_due() {
    let feed = "BEGIN:VCALENDAR\r\n\
        BEGIN:VTODO\r\nUID:a\r\nSUMMARY:Een\r\nDUE;VALUE=DATE:20261112\r\n\
        RRULE:FREQ=DAILY\r\nEND:VTODO\r\n\
        BEGIN:VTODO\r\nUID:b\r\nSUMMARY:Twee\r\nDUE:20261112T120000Z\r\n\
        STATUS:COMPLETED\r\nEND:VTODO\r\n\
        BEGIN:VTODO\r\nUID:c\r\nSUMMARY:Zonder datum\r\nEND:VTODO\r\n\
        END:VCALENDAR\r\n";
    let events = ical::parse(feed.as_bytes()).unwrap().events;
    let tasks: Vec<_> = events.iter().map(|event| event.task).collect();
    assert_eq!(tasks, [Some(Task::Open), Some(Task::Done)]);
    assert!(events[0].recurrence.is_empty());
    let stamp = super::date::Timestamp::from_unix_seconds(0);
    let again = ical::parse(write::write(&events, None, stamp).as_bytes()).unwrap();
    assert_eq!(again.events, events);
}

#[test]
fn days_count_open_to_dos_and_old_ones_stay_until_ticked() {
    let mut kept = store(&[
        "taak oud 2 november",
        "taak bellen vandaag",
        "taak klaar vandaag",
        "vandaag 12u lunch",
    ]);
    // A date without a year is the next one: put the old one back.
    let old = kept.own_events()[0].uid.clone();
    let mut draft = super::store::Draft::of(&kept.own_events()[0]);
    let (start, end) = (date(2026, 11, 2), date(2026, 11, 3));
    draft.time = EventTime::AllDay { start, end };
    kept.edit(&old, draft).unwrap();
    let done = kept.own_events()[2].uid.clone();
    kept.tick(&done).unwrap();
    let kept = Arc::new(kept);
    let today = date(2026, 11, 10);
    let sources = kept.sources();
    let zones = zones();
    let agenda = Agenda::build(&sources, &zones, BRUSSELS, date(2026, 11, 9), 7);
    let dots = &agenda.dots()[1];
    assert_eq!((dots.day, dots.events, dots.tasks), (today, 1, 1));
    let late = agenda.overdue(today);
    assert_eq!(late.len(), 1);
    assert_eq!(late[0].entry.event.uid, old);
}
