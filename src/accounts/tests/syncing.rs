//! Bringing a calendar and its copy together.

use std::collections::BTreeSet;

use crate::accounts::discover::{self, Seen};
use crate::accounts::shelf::{Act, Change, Shelf, Shown, events};
use crate::accounts::sync::{Done, Sync};
use crate::accounts::testing::{Rules, Server, WORK, ics, plain, url};
use crate::calendar::sync::Failure;
use crate::calendar::testing::date;
use crate::net::FetchError;

/// A calendar on a server and the copy of it here.
#[derive(Default)]
struct Pair {
    server: Server,
    shelf: Shelf,
    held: Option<String>,
}

impl Pair {
    /// With these events on both sides.
    fn with(names: &[&str]) -> Self {
        let mut pair = Self::default();
        for name in names {
            pair.server.set(name, &ics(name, "Oud"));
        }
        assert_eq!(pair.sync().1, None);
        pair.server.asked();
        pair
    }

    fn seen(&self) -> Result<Seen, Failure> {
        let home = url("https://cal.example.com/dav/c/sam/");
        let mut found = self.server.with_door(|door| discover::list(door, &home))?;
        Ok(found.remove(0))
    }

    fn run(&self) -> Done {
        let seen = self.seen().unwrap();
        self.server.with_door(|door| {
            Sync {
                door,
                seen: &seen,
                shelf: &self.shelf,
                today: date(2026, 3, 1),
                held: self.held.as_deref(),
            }
            .run()
        })
    }

    fn sync(&mut self) -> (Shown, Option<Failure>) {
        let done = self.run();
        if let Some(mark) = done.mark {
            self.shelf.mark = mark;
        }
        (self.shelf.apply(done.changes), done.failure)
    }

    fn change(&mut self, name: &str, summary: &str) {
        self.shelf.put(&path(name), name, ics(name, summary));
    }

    /// The titles of what is here, by name.
    fn here(&self) -> Vec<String> {
        let items = self.shelf.items.values();
        let shown = items.filter_map(|item| item.shown());
        shown.map(|data| title(data)).collect()
    }

    fn there(&self) -> Vec<String> {
        let names = self.server.names();
        names
            .iter()
            .map(|name| title(&self.server.get(name).unwrap()))
            .collect()
    }
}

fn path(name: &str) -> String {
    format!("{WORK}{name}")
}

fn title(data: &str) -> String {
    events(data)[0].summary.clone()
}

fn titles(events: &[crate::calendar::event::Event]) -> Vec<&str> {
    events.iter().map(|event| event.summary.as_str()).collect()
}

#[test]
fn the_first_sync_brings_everything_and_the_second_nothing() {
    let mut pair = Pair::default();
    for at in 0..120 {
        let name = format!("{at:03}");
        pair.server.set(&name, &ics(&name, "Overleg"));
    }
    let (shown, failure) = pair.sync();
    assert_eq!(failure, None);
    assert_eq!(shown.events.len(), 120);
    assert_eq!(pair.here().len(), 120);
    pair.server.asked();
    let (shown, _) = pair.sync();
    assert!(shown.events.is_empty() && shown.uids.is_empty());
    // Only the list of calendars was asked for.
    assert_eq!(pair.server.asked().len(), 1);
}

#[test]
fn only_what_changed_on_the_server_is_fetched() {
    let mut pair = Pair::with(&["a", "b", "c"]);
    pair.server.set("a", &ics("a", "Nieuw"));
    pair.server.drop_item("b");
    let (shown, failure) = pair.sync();
    assert_eq!(failure, None);
    assert_eq!(titles(&shown.events), ["Nieuw"]);
    let uids: BTreeSet<String> = ["a", "b"].map(str::to_owned).into();
    assert_eq!(shown.uids, uids);
    assert_eq!(pair.here(), ["Nieuw", "Oud"]);
    assert!(shown.rescued.is_empty());
    // The list, what changed, and the one event.
    assert_eq!(pair.server.asked().len(), 3);
}

#[test]
fn a_state_the_server_forgot_is_worked_out_again() {
    for rules in [
        Rules {
            forgotten: 99,
            ..Rules::default()
        },
        Rules {
            stateless: true,
            ..Rules::default()
        },
    ] {
        let mut pair = Pair::with(&["a", "b", "c"]);
        pair.server.rules(rules);
        pair.server.set("c", &ics("c", "Nieuw"));
        pair.server.drop_item("a");
        let (shown, failure) = pair.sync();
        assert_eq!(failure, None);
        assert_eq!(titles(&shown.events), ["Nieuw"]);
        assert_eq!(pair.here(), ["Oud", "Nieuw"]);
    }
}

#[test]
fn a_new_event_goes_to_the_server_once() {
    for quiet in [false, true] {
        let mut pair = Pair::with(&["a"]);
        pair.server.rules(Rules {
            quiet,
            ..Rules::default()
        });
        pair.change("nieuw", "Tandarts");
        let (_, failure) = pair.sync();
        assert_eq!(failure, None);
        assert_eq!(pair.there(), ["Oud", "Tandarts"]);
        assert!(!pair.shelf.is_pending());
        assert!(!pair.shelf.items[&path("nieuw")].etag.is_empty());
        pair.sync();
        pair.server.asked();
        pair.sync();
        assert_eq!(pair.server.asked().len(), 1);
    }
}

#[test]
fn a_change_goes_only_over_the_version_the_user_saw() {
    let mut pair = Pair::with(&["a"]);
    pair.change("a", "Van mij");
    pair.sync();
    assert_eq!(pair.there(), ["Van mij"]);

    pair.server.set("a", &ics("a", "Van een ander"));
    pair.change("a", "Weer van mij");
    let (shown, failure) = pair.sync();
    assert_eq!(failure, None);
    // The server wins, and what the user wrote is handed back.
    assert_eq!(pair.there(), ["Van een ander"]);
    assert_eq!(pair.here(), ["Van een ander"]);
    assert_eq!(titles(&shown.rescued), ["Weer van mij"]);
    assert!(!pair.shelf.is_pending());
}

#[test]
fn a_change_to_what_was_deleted_there_is_handed_back() {
    let mut pair = Pair::with(&["a"]);
    pair.server.drop_item("a");
    pair.change("a", "Van mij");
    let (shown, _) = pair.sync();
    assert_eq!(titles(&shown.rescued), ["Van mij"]);
    assert!(pair.here().is_empty() && pair.there().is_empty());
}

#[test]
fn a_deleted_event_goes_from_the_server_unless_it_changed_there() {
    let mut pair = Pair::with(&["a", "b"]);
    pair.server.set("b", &ics("b", "Belangrijk"));
    pair.shelf.delete(&path("a"));
    pair.shelf.delete(&path("b"));
    assert!(pair.here().is_empty());
    let (shown, failure) = pair.sync();
    assert_eq!(failure, None);
    assert_eq!(pair.there(), ["Belangrijk"]);
    assert_eq!(pair.here(), ["Belangrijk"]);
    assert!(shown.rescued.is_empty());
}

#[test]
fn nothing_the_user_did_not_delete_goes_from_the_server() {
    let mut pair = Pair::with(&["a", "b"]);
    // A list that leaves one out is no reason to delete it there.
    let empty = "<multistatus xmlns='DAV:'/>";
    pair.shelf.mark.token.clear();
    pair.shelf.mark.ctag.clear();
    let mut answer = plain(207);
    answer.body = empty.as_bytes().to_vec();
    pair.server.force("REPORT", Ok(answer));
    pair.sync();
    assert!(pair.here().is_empty());
    let asked = pair.server.asked();
    assert!(!asked.iter().any(|asked| asked.starts_with("DELETE")));
    assert_eq!(pair.there().len(), 2);
}

#[test]
fn an_event_that_was_never_sent_is_deleted_without_asking() {
    let mut pair = Pair::with(&["a"]);
    pair.change("nieuw", "Toch niet");
    pair.shelf.delete(&path("nieuw"));
    pair.sync();
    let asked = pair.server.asked();
    assert!(!asked.iter().any(|asked| asked.starts_with("DELETE")));
    assert!(!pair.shelf.items.contains_key(&path("nieuw")));
}

#[test]
fn a_change_that_can_be_taken_back_waits() {
    let mut pair = Pair::with(&["a"]);
    let before = pair.shelf.items[&path("a")].clone();
    pair.shelf.delete(&path("a"));
    pair.held = Some(path("a"));
    pair.sync();
    assert_eq!(pair.there(), ["Oud"]);
    pair.shelf.restore(&path("a"), before);
    assert_eq!(pair.here(), ["Oud"]);
    pair.held = None;
    pair.sync();
    assert_eq!(
        (pair.there(), pair.here()),
        (vec!["Oud".into()], vec!["Oud".into()])
    );
}

#[test]
fn a_later_change_outlives_the_answer_to_an_earlier_one() {
    let mut pair = Pair::with(&["a"]);
    pair.change("a", "Een");
    let done = pair.run();
    pair.change("a", "Twee");
    pair.shelf.apply(done.changes);
    assert_eq!(pair.here(), ["Twee"]);
    pair.sync();
    assert_eq!(pair.there(), ["Twee"]);

    // The same when the server does not say what it calls the version.
    pair.server.rules(Rules {
        quiet: true,
        ..Rules::default()
    });
    pair.change("a", "Drie");
    let done = pair.run();
    pair.change("a", "Vier");
    let shown = pair.shelf.apply(done.changes);
    assert!(shown.rescued.is_empty());
    assert_eq!(titles(&shown.events), ["Vier"]);
    pair.sync();
    assert_eq!(pair.there(), ["Vier"]);
}

#[test]
fn trouble_keeps_the_change_for_the_next_time() {
    for (answer, failure) in [
        (Ok(plain(503)), Failure::Server),
        (Ok(plain(401)), Failure::SignIn),
        (Err(FetchError::Unreachable), Failure::Offline),
    ] {
        let mut pair = Pair::with(&["a"]);
        pair.change("a", "Van mij");
        pair.server.force("PUT", answer);
        let (shown, problem) = pair.sync();
        assert_eq!(problem, Some(failure));
        assert!(shown.rescued.is_empty());
        assert!(pair.shelf.is_pending());
        assert_eq!(pair.here(), ["Van mij"]);
        assert_eq!(pair.sync().1, None);
        assert_eq!(pair.there(), ["Van mij"]);
    }
}

#[test]
fn what_the_server_will_not_take_is_handed_back() {
    let mut pair = Pair::with(&["a"]);
    pair.change("nieuw", "Mag niet");
    pair.server.force("PUT", Ok(plain(403)));
    let (shown, failure) = pair.sync();
    assert_eq!(failure, None);
    assert_eq!(titles(&shown.rescued), ["Mag niet"]);
    assert_eq!(pair.here(), ["Oud"]);
}

#[test]
fn broken_answers_change_nothing() {
    for body in ["", "<html/>", "<multistatus xmlns='DAV:'><response>"] {
        let mut pair = Pair::with(&["a"]);
        pair.server.set("a", &ics("a", "Nieuw"));
        let mut answer = plain(207);
        answer.body = body.as_bytes().to_vec();
        pair.server.force("REPORT", Ok(answer));
        let (shown, failure) = pair.sync();
        assert_eq!(failure, Some(Failure::Server));
        assert!(shown.uids.is_empty());
        assert_eq!(pair.here(), ["Oud"]);
        pair.sync();
        assert_eq!(pair.here(), ["Nieuw"]);
    }
}

#[test]
fn an_answer_that_is_too_large_is_asked_in_pieces() {
    let mut pair = Pair::default();
    for name in ["a", "b", "c", "d"] {
        pair.server.set(name, &ics(name, "Overleg"));
    }
    let seen = pair.seen().unwrap();
    assert!(!seen.token.is_empty());
    // First the list, then the events.
    let list = pair.server.with_door(|door| {
        let today = date(2026, 3, 1);
        door.report(
            &url(&seen.url),
            "1",
            &crate::accounts::dav::events_between(today, today),
        )
    });
    pair.server.force("REPORT", Ok(list.ok().unwrap().response));
    pair.server.force("REPORT", Err(FetchError::TooLarge));
    let (shown, failure) = pair.sync();
    assert_eq!(failure, None);
    assert_eq!(shown.events.len(), 4);
}

#[test]
fn what_was_not_sent_can_be_taken_along() {
    let mut pair = Pair::with(&["a", "b"]);
    pair.change("nieuw", "Nieuw");
    pair.change("a", "Anders");
    pair.shelf.delete(&path("b"));
    assert_eq!(titles(&pair.shelf.unsent()), ["Anders", "Nieuw"]);
    assert!(matches!(
        pair.shelf.items[&path("b")].pending.as_ref().unwrap().act,
        Act::Delete
    ));
    assert!(!format!("{:?}", pair.shelf.items).contains("Anders"));
}

#[test]
fn an_answer_for_something_that_is_not_here_is_ignored() {
    let mut shelf = Shelf::default();
    let href = path("weg");
    let shown = shelf.apply(vec![
        Change::Kept {
            href: href.clone(),
            edit: 1,
            etag: "x".into(),
            data: "y".into(),
        },
        Change::Refused {
            href: href.clone(),
            edit: 1,
        },
        Change::Gone { href },
    ]);
    assert!(shown.uids.is_empty() && shelf.items.is_empty());
}
