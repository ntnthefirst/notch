//! These tests write in a folder of their own under `target/`. Links are
//! sealed and opened for real, which touches nothing of the user.

use super::*;
use crate::calendar::event::EventTime;
use crate::calendar::store::Draft;
use crate::calendar::testing::{date, utc};
use crate::storage::testing::TestDir;

const LINK: &str = "https://calendar.example.com/private-0123456789abcdef/basic.ics";
const FEED: &str = "BEGIN:VCALENDAR\r\nX-WR-CALNAME:Werk\r\nBEGIN:VEVENT\r\nUID:a\r\n\
                    DTSTART:20260305T090000Z\r\nSUMMARY:Standup\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

fn stamp() -> Timestamp {
    utc(2026, 3, 4, 9, 0)
}

fn birthday() -> Draft {
    let day = EventTime::AllDay {
        start: date(2026, 6, 3),
        end: date(2026, 6, 4),
    };
    Draft::new("Verjaardag Mila", day)
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

#[test]
fn a_folder_without_files_gives_an_empty_store() {
    let test = TestDir::new("calendar-empty");
    let saved = load(&test.data_dir());
    assert_eq!(saved.store, Store::new());
    assert_eq!(saved.links, Links::new());
    assert!(saved.problems.is_empty());
    assert!(load_feed(&test.data_dir(), 1).is_none());
    assert_eq!(forget_feed(&test.data_dir(), 1), Ok(()));
}

#[test]
fn the_saved_list_does_not_contain_the_link() {
    let test = TestDir::new("calendar-sealed");
    let dir = test.data_dir();
    let mut store = Store::new();
    let work = store.subscribe("Werk", 3).unwrap();
    let mut links = Links::new();
    links.set(work, SecretLink::new(LINK).unwrap());
    save_list(&dir, &store, &links).unwrap();

    let file = dir.read(LIST_FILE).unwrap().unwrap();
    assert!(contains(&file, "Werk"));
    for part in [
        LINK,
        "https://",
        "calendar.example.com",
        "example",
        "private-0123456789abcdef",
        "basic.ics",
    ] {
        assert!(!contains(&file, part), "the file holds {part}");
    }
    // Nor in any other form that is easy to undo.
    let hex: String = LINK.bytes().map(|byte| format!("{byte:02x}")).collect();
    assert!(!contains(&file, &hex));
    assert!(!contains(&file, &hex[..32]));

    // Nothing else was written, and the link opens again.
    assert_eq!(
        TestDir::names_in(&dir.root().join("calendar")),
        ["calendars.json"]
    );
    let saved = load(&dir);
    assert!(saved.problems.is_empty());
    assert_eq!(saved.links.get(work).map(SecretLink::expose), Some(LINK));
    assert_eq!(saved.store.subscriptions(), store.subscriptions());
}

#[test]
fn everything_comes_back_as_it_was_saved() {
    let test = TestDir::new("calendar-round-trip");
    let dir = test.data_dir();
    let mut store = Store::new();
    store.create(birthday()).unwrap();
    let removed = store
        .create(Draft::new("Weg", birthday().time))
        .unwrap()
        .uid
        .clone();
    store.delete(&removed).unwrap();
    let work = store.subscribe("Werk; team, 2026", 3).unwrap();
    let home = store.subscribe("", 250).unwrap();
    let mut links = Links::new();
    links.set(work, SecretLink::new(LINK).unwrap());
    save_own(&dir, &store, stamp()).unwrap();
    save_list(&dir, &store, &links).unwrap();
    save_feed(&dir, work, FEED.as_bytes()).unwrap();

    let mut saved = load(&dir);
    assert!(saved.problems.is_empty());
    assert!(saved.store == store);
    // The number of the event that was removed is not given out again.
    assert_eq!(saved.store.serial(), 2);
    assert_eq!(saved.links, links);
    assert!(saved.links.get(home).is_none());

    let feed = load_feed(&dir, work).unwrap();
    assert_eq!(feed.events.len(), 1);
    saved.store.refresh(work, feed).unwrap();
    assert_eq!(saved.store.subscriptions()[0].events[0].summary, "Standup");
    assert!(load_feed(&dir, home).is_none());

    // Forgetting one calendar leaves the files of the others alone.
    save_feed(&dir, home, FEED.as_bytes()).unwrap();
    forget_feed(&dir, work).unwrap();
    assert!(load_feed(&dir, work).is_none());
    assert!(load_feed(&dir, home).is_some());
    let names = TestDir::names_in(&dir.root().join("calendar"));
    assert_eq!(names, ["calendars.json", "feed-2.ics", "own.ics"]);
}

#[test]
fn a_link_that_does_not_open_is_reported_and_the_calendar_kept() {
    let test = TestDir::new("calendar-lost-link");
    let dir = test.data_dir();
    let list = r#"{"version":1,"serial":4,"calendars":[
        {"id":1,"name":"Werk","colour":3,"link":"0011223344"},
        {"id":2,"name":"Thuis","colour":1}
    ]}"#;
    dir.write(LIST_FILE, list.as_bytes()).unwrap();
    let saved = load(&dir);
    assert_eq!(saved.problems, [Problem::LinkLost(1)]);
    assert_eq!(saved.links, Links::new());
    assert_eq!(saved.store.subscriptions().len(), 2);
    assert_eq!(saved.store.serial(), 4);
    // Saving again keeps both calendars, now without a link that was lost.
    save_list(&dir, &saved.store, &saved.links).unwrap();
    let again = load(&dir);
    assert!(again.problems.is_empty());
    assert_eq!(again.store.subscriptions().len(), 2);
}

#[test]
fn damaged_files_are_set_aside_and_reported() {
    let test = TestDir::new("calendar-damaged");
    let dir = test.data_dir();
    dir.write(OWN_FILE, b"<html>not a calendar</html>").unwrap();
    dir.write(LIST_FILE, b"{ half a file").unwrap();
    dir.write("calendar/feed-1.ics", b"<html>").unwrap();
    let saved = load(&dir);
    assert_eq!(saved.problems, [Problem::Damaged, Problem::Damaged]);
    assert_eq!(saved.store, Store::new());
    assert!(load_feed(&dir, 1).is_none());
    let names = TestDir::names_in(&dir.root().join("calendar"));
    assert_eq!(
        names,
        [
            "calendars.json",
            "calendars.json.bad-1",
            "feed-1.ics",
            "own.ics",
            "own.ics.bad-1"
        ]
    );
    let kept = dir.read("calendar/own.ics.bad-1").unwrap().unwrap();
    assert_eq!(kept, b"<html>not a calendar</html>");
}

#[test]
fn every_problem_has_a_sentence_in_both_languages() {
    for problem in [Problem::Damaged, Problem::Unreadable, Problem::LinkLost(1)] {
        assert!(!problem.sentence(Lang::Nl).is_empty());
        assert_ne!(problem.sentence(Lang::Nl), problem.sentence(Lang::En));
    }
    assert!(!SaveError::Seal.sentence(Lang::Nl).is_empty());
}
