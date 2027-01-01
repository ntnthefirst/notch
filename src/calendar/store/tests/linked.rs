//! Events that come from a calendar of an account, or end up out of one.

use std::collections::BTreeSet;

use super::*;
use crate::calendar::store::words::{compose, revise};

fn event(uid: &str, summary: &str) -> Event {
    compose(uid.to_owned(), hour(summary, 5, 9)).unwrap()
}

fn uids(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn shown(store: &Store, calendar: u32) -> Vec<String> {
    let sources = store.sources();
    let id = CalendarId::Subscribed(calendar);
    let found = sources.iter().find(|source| source.calendar == id).unwrap();
    let titles = found.events.iter().map(|event| event.summary.clone());
    titles.collect()
}

#[test]
fn an_event_is_revised_without_losing_what_was_skipped() {
    let mut event = event("a", "Overleg");
    event.recurrence.excluded.push(When::Day(date(2024, 3, 5)));
    revise(&mut event, hour("Groot overleg", 5, 9)).unwrap();
    assert_eq!(event.summary, "Groot overleg");
    assert_eq!((event.sequence, event.recurrence.excluded.len()), (1, 1));
    revise(&mut event, hour("Groot overleg", 6, 9)).unwrap();
    assert!(event.recurrence.excluded.is_empty());
}

#[test]
fn an_event_of_another_calendar_is_taken_over_under_a_new_name() {
    let mut store = Store::new();
    let own = store.create(hour("Van mij", 5, 9)).unwrap().uid.clone();
    store.adopt(event(&own, "Van de server")).unwrap();
    assert_eq!(titles(&store), ["Van mij", "Van de server"]);
    assert_ne!(store.own_events()[1].uid, own);
}

#[test]
fn a_calendar_is_changed_by_what_differs() {
    let mut store = Store::new();
    let id = store.subscribe("Werk", 1).unwrap();
    let all = vec![event("a", "Een"), event("b", "Twee")];
    store
        .amend(id, &BTreeSet::new(), all, NamedZones::new())
        .unwrap();
    assert_eq!(shown(&store, id), ["Een", "Twee"]);
    let changed = vec![event("a", "Eerste")];
    store
        .amend(id, &uids(&["a", "b"]), changed, NamedZones::new())
        .unwrap();
    assert_eq!(shown(&store, id), ["Eerste"]);
    let unknown = store.amend(99, &BTreeSet::new(), Vec::new(), NamedZones::new());
    assert_eq!(unknown, Err(StoreError::UnknownCalendar));
}
