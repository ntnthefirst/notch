//! The worker and the calendars it keeps up to date, against a network
//! that is a script: nothing here contacts anybody.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::testing::{answer, feed, fresh, not_modified};
use super::*;
use crate::calendar::date::{Span, Timestamp};
use crate::calendar::limits::{
    MAX_FEED_BYTES, SYNC_INTERVAL_MINUTES, SYNC_RETRY_MINUTES, SYNC_STEP_MS, SYNC_TIMEOUT_SECONDS,
};
use crate::calendar::store::Store;
use crate::calendar::testing::utc;
use crate::net::FetchError;
use crate::net::testing::{Asked, FakeFetcher, moved};
use crate::platform::protect::SecretLink;
use crate::strings::Lang;

const WORK: &str = "https://calendar.example.com/private-work/basic.ics";
const HOME: &str = "https://calendar.example.org/private-home/basic.ics";

/// Long enough for a thread to get its turn on a busy machine; a test
/// that passes never waits this long.
const PATIENCE: Duration = Duration::from_secs(60);

fn now() -> Timestamp {
    utc(2026, 3, 4, 9, 0)
}

fn after(minutes: i64) -> Timestamp {
    now().plus(Span::minutes(minutes))
}

/// Feeds that were handed on to be kept, with the number of their
/// calendar.
type Kept = Arc<Mutex<Vec<(u32, Vec<u8>)>>>;

struct Fixture {
    network: FakeFetcher,
    feeds: Feeds,
    store: Store,
    /// Gets a message each time the worker has finished a fetch.
    finished: Receiver<()>,
    /// What the worker handed on to be kept.
    kept: Kept,
}

impl Fixture {
    fn new() -> Self {
        let network = FakeFetcher::default();
        let (notify, finished) = channel();
        let kept = Kept::default();
        let keeper = Arc::clone(&kept);
        let worker = Worker::start(
            Box::new(network.clone()),
            move |calendar, body| keeper.lock().unwrap().push((calendar, body.to_vec())),
            move || {
                let _ = notify.send(());
            },
        )
        .unwrap();
        Self {
            network,
            feeds: Feeds::new(worker),
            store: Store::new(),
            finished,
            kept,
        }
    }

    fn subscribe(&mut self, name: &str, link: &str) -> u32 {
        let calendar = self.store.subscribe(name, 1).unwrap();
        self.feeds.add(calendar, SecretLink::new(link).unwrap());
        calendar
    }

    /// Waits for this many fetches to finish and picks up the results.
    fn collect(&mut self, fetches: usize, at: Timestamp) -> Vec<Report> {
        for _ in 0..fetches {
            self.finished.recv_timeout(PATIENCE).unwrap();
        }
        self.feeds.collect(&mut self.store, at)
    }

    fn titles(&self, calendar: u32) -> Vec<&str> {
        let calendars = self.store.subscriptions().iter();
        let events = calendars
            .filter(|subscribed| subscribed.id == calendar)
            .flat_map(|subscribed| subscribed.events.iter());
        events.map(|event| event.summary.as_str()).collect()
    }
}

#[test]
fn a_calendar_is_fetched_and_its_events_end_up_in_the_store() {
    let mut fixture = Fixture::new();
    let work = fixture.subscribe("Werk", WORK);
    fixture
        .network
        .answer(Ok(fresh("Standup", Some("v1"), None)));

    // Nothing is due at a moment: the fetch is on its way.
    assert_eq!(fixture.feeds.run(now(), false), None);
    assert!(fixture.feeds.state(work).unwrap().busy);
    // Running again does not fetch a second time.
    assert_eq!(fixture.feeds.run(now(), false), None);

    let reports = fixture.collect(1, after(1));
    let updated = Report {
        calendar: work,
        settled: Settled::Updated,
    };
    assert_eq!(reports, [updated]);
    assert_eq!(fixture.titles(work), ["Standup"]);
    assert_eq!(*fixture.kept.lock().unwrap(), [(work, feed("Standup"))]);

    // The request was for the link that was handed in, for a calendar,
    // within the limits.
    let expected = Asked {
        url: WORK.to_owned(),
        accept: "text/calendar".to_owned(),
        etag: None,
        modified: None,
        timeout_ms: SYNC_STEP_MS,
        total_ms: SYNC_TIMEOUT_SECONDS * 1_000,
        max_bytes: MAX_FEED_BYTES,
    };
    assert_eq!(fixture.network.requests(), [expected]);

    // The one timer value: a regular refresh later.
    let next = after(1 + SYNC_INTERVAL_MINUTES);
    assert_eq!(fixture.feeds.run(after(1), false), Some(next));
    assert_eq!(fixture.network.asked().len(), 1);
    fixture.feeds.finish();
}

#[test]
fn the_next_fetch_names_the_version_and_an_unchanged_feed_keeps_the_events() {
    let mut fixture = Fixture::new();
    let work = fixture.subscribe("Werk", WORK);
    let modified = "Wed, 04 Mar 2026 08:00:00 GMT";
    fixture
        .network
        .answer(Ok(fresh("Standup", Some("\"v1\""), Some(modified))));
    fixture.network.answer(Ok(not_modified()));

    fixture.feeds.run(now(), false);
    fixture.collect(1, now());
    let later = after(SYNC_INTERVAL_MINUTES);
    assert_eq!(fixture.feeds.run(later, false), None);
    let reports = fixture.collect(1, later);
    assert_eq!(reports[0].settled, Settled::Unchanged);
    assert_eq!(fixture.titles(work), ["Standup"]);

    let asked = fixture.network.requests();
    assert_eq!(asked.len(), 2);
    assert_eq!(
        (asked[0].etag.as_deref(), asked[0].modified.as_deref()),
        (None, None)
    );
    assert_eq!(asked[1].etag.as_deref(), Some("\"v1\""));
    assert_eq!(asked[1].modified.as_deref(), Some(modified));
    // Only the fresh feed was handed on to be kept.
    assert_eq!(fixture.kept.lock().unwrap().len(), 1);
    fixture.feeds.finish();
}

#[test]
fn a_failure_is_one_sentence_and_the_calendar_is_tried_again_later() {
    let mut fixture = Fixture::new();
    let work = fixture.subscribe("Werk", WORK);
    fixture.network.answer(Err(FetchError::Unreachable));
    fixture.network.answer(Ok(answer(404)));
    fixture.network.answer(Ok(fresh("Standup", None, None)));

    fixture.feeds.run(now(), false);
    let reports = fixture.collect(1, now());
    assert_eq!(reports[0].settled, Settled::Failed(Failure::Offline));
    let Settled::Failed(failure) = reports[0].settled else {
        panic!("a failure");
    };
    for lang in [Lang::Nl, Lang::En] {
        let sentence = failure.sentence(lang);
        assert!(!sentence.contains("example") && !sentence.contains("https"));
        assert_eq!(sentence.lines().count(), 1);
    }
    assert!(!format!("{reports:?}").contains("example"));

    // Not again until the wait is over, and the wait doubles.
    let first_retry = after(SYNC_RETRY_MINUTES);
    assert_eq!(fixture.feeds.run(now(), false), Some(first_retry));
    assert_eq!(fixture.network.asked().len(), 1);
    assert_eq!(fixture.feeds.run(first_retry, false), None);
    let reports = fixture.collect(1, first_retry);
    assert_eq!(reports[0].settled, Settled::Failed(Failure::Gone));
    let second_retry = first_retry.plus(Span::minutes(SYNC_RETRY_MINUTES * 2));
    assert_eq!(fixture.feeds.run(first_retry, false), Some(second_retry));
    assert_eq!(fixture.feeds.state(work).unwrap().failures, 2);

    // Once it works, the count starts over.
    fixture.feeds.run(second_retry, false);
    fixture.collect(1, second_retry);
    assert_eq!(fixture.feeds.state(work).unwrap().failures, 0);
    assert_eq!(fixture.titles(work), ["Standup"]);
    fixture.feeds.finish();
}

#[test]
fn battery_saving_holds_fetches_back_unless_the_user_asks() {
    let mut fixture = Fixture::new();
    let work = fixture.subscribe("Werk", WORK);
    let home = fixture.subscribe("Thuis", HOME);
    fixture.network.answer(Ok(fresh("Verjaardag", None, None)));

    assert_eq!(fixture.feeds.run(now(), true), None);
    assert!(fixture.network.asked().is_empty());

    fixture.feeds.ask(home);
    assert_eq!(fixture.feeds.run(now(), true), None);
    let reports = fixture.collect(1, now());
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].calendar, home);
    assert_eq!(fixture.titles(home), ["Verjaardag"]);
    assert!(fixture.titles(work).is_empty());
    assert_eq!(fixture.network.asked(), [HOME]);

    // Asking once is one fetch.
    assert_eq!(fixture.feeds.run(after(1), true), None);
    assert_eq!(fixture.network.asked().len(), 1);
    fixture.feeds.finish();
}

#[test]
fn asking_for_everything_fetches_every_calendar_in_turn() {
    let mut fixture = Fixture::new();
    let work = fixture.subscribe("Werk", WORK);
    let home = fixture.subscribe("Thuis", HOME);
    for title in ["Standup", "Verjaardag", "Retro", "Feest"] {
        fixture.network.answer(Ok(fresh(title, None, None)));
    }
    fixture.feeds.run(now(), false);
    fixture.collect(2, now());
    assert_eq!(fixture.titles(work), ["Standup"]);
    assert_eq!(fixture.titles(home), ["Verjaardag"]);

    // Neither is due, but the user asks.
    assert!(fixture.feeds.run(after(1), false).is_some());
    assert_eq!(fixture.network.asked().len(), 2);
    fixture.feeds.ask_all();
    assert_eq!(fixture.feeds.run(after(1), false), None);
    fixture.collect(2, after(1));
    assert_eq!(fixture.titles(work), ["Retro"]);
    assert_eq!(fixture.titles(home), ["Feest"]);
    assert_eq!(fixture.network.asked(), [WORK, HOME, WORK, HOME]);
    fixture.feeds.finish();
}

#[test]
fn a_fetch_for_a_calendar_that_was_removed_comes_to_nothing() {
    let mut fixture = Fixture::new();
    let work = fixture.subscribe("Werk", WORK);
    fixture.network.answer(Ok(fresh("Oud", None, None)));
    fixture.feeds.run(now(), false);

    // The user unsubscribes and subscribes to something else, which gets
    // the same number, while the fetch is on its way.
    fixture.store.unsubscribe(work).unwrap();
    fixture.feeds.remove(work);
    let other = fixture.subscribe("Thuis", HOME);
    assert_eq!(other, work);
    assert!(fixture.collect(1, now()).is_empty());
    assert!(fixture.titles(other).is_empty());

    // Its own fetch does arrive.
    fixture.network.answer(Ok(fresh("Nieuw", None, None)));
    fixture.feeds.run(now(), false);
    assert_eq!(fixture.collect(1, now()).len(), 1);
    assert_eq!(fixture.titles(other), ["Nieuw"]);
    fixture.feeds.finish();
}

#[test]
fn a_calendar_that_is_gone_from_the_store_is_no_longer_fetched() {
    let mut fixture = Fixture::new();
    let work = fixture.subscribe("Werk", WORK);
    fixture.network.answer(Ok(fresh("Standup", None, None)));
    fixture.feeds.run(now(), false);
    fixture.store.unsubscribe(work).unwrap();
    let reports = fixture.collect(1, now());
    assert_eq!(reports[0].settled, Settled::Removed);
    assert!(fixture.feeds.state(work).is_none());
    assert_eq!(fixture.feeds.run(after(10_000), false), None);
    assert_eq!(fixture.network.asked().len(), 1);
    fixture.feeds.finish();
}

#[test]
fn a_worker_that_is_stopped_first_finishes_what_it_was_given() {
    let network = FakeFetcher::default();
    network.answer(Ok(fresh("Standup", None, None)));
    network.answer(Err(FetchError::Unreachable));
    let worker = Worker::start(Box::new(network.clone()), |_, _| {}, || {}).unwrap();
    for (ticket, link) in [(1, WORK), (2, HOME)] {
        let job = Job {
            calendar: 7,
            ticket,
            link: SecretLink::new(link).unwrap(),
            etag: None,
            modified: None,
        };
        assert!(worker.send(job));
    }
    let done = worker.finish();
    assert_eq!(done.len(), 2);
    assert_eq!((done[0].calendar, done[0].ticket), (7, 1));
    assert!(matches!(done[0].outcome, Outcome::Fresh { .. }));
    assert_eq!(done[1].outcome, Outcome::Failed(Failure::Offline));
    assert!(!format!("{done:?}").contains("Standup"));
    assert_eq!(network.asked().len(), 2);
}

#[test]
fn a_feed_is_followed_to_where_its_server_sends_the_request() {
    let mut fixture = Fixture::new();
    let work = fixture.subscribe(
        "Werk",
        "webcal://Calendar.Example.com/private-work/basic.ics#top",
    );
    let elsewhere = "https://feeds.example.net/private-work.ics";
    fixture.network.answer(moved(301, elsewhere));
    fixture
        .network
        .answer(Ok(fresh("Standup", Some("v1"), None)));
    fixture.network.answer(moved(301, elsewhere));
    fixture.network.answer(Ok(not_modified()));

    fixture.feeds.run(now(), false);
    assert_eq!(fixture.collect(1, now())[0].settled, Settled::Updated);
    assert_eq!(fixture.titles(work), ["Standup"]);
    // The part after `#` is not sent, and the name of the server is
    // written the one way servers are named.
    assert_eq!(fixture.network.asked(), [WORK, elsewhere]);

    // The version goes along to every address on the way.
    let later = after(SYNC_INTERVAL_MINUTES);
    fixture.feeds.run(later, false);
    assert_eq!(fixture.collect(1, later)[0].settled, Settled::Unchanged);
    let asked = fixture.network.requests();
    assert_eq!(asked.len(), 4);
    for request in &asked[2..] {
        assert_eq!(request.etag.as_deref(), Some("v1"));
        assert_eq!(request.accept, "text/calendar");
    }
    fixture.feeds.finish();
}

#[test]
fn a_feed_is_not_followed_away_from_https_or_into_the_local_network() {
    for target in [
        "http://calendar.example.com/private-work/basic.ics",
        "https://192.168.1.10/basic.ics",
        "https://localhost/basic.ics",
        "file:///C:/Users/me/agenda.ics",
    ] {
        let mut fixture = Fixture::new();
        let work = fixture.subscribe("Werk", WORK);
        fixture.network.answer(moved(302, target));
        fixture.feeds.run(now(), false);
        let reports = fixture.collect(1, now());
        assert_eq!(
            reports[0].settled,
            Settled::Failed(Failure::NotSecure),
            "{target}"
        );
        // Nothing was sent to where the server pointed.
        assert_eq!(fixture.network.asked(), [WORK], "{target}");
        assert!(fixture.titles(work).is_empty());
        fixture.feeds.finish();
    }
}

#[test]
fn a_link_the_app_will_not_ask_fails_without_a_request() {
    let links = [
        ("https://192.168.1.10/agenda.ics", Failure::Local),
        ("https://nas.local/agenda.ics", Failure::Local),
        ("https://localhost:8443/agenda.ics", Failure::Local),
        ("https://calendar.example.com/a/../b.ics", Failure::BadLink),
        ("https://calendar.example.com/{id}.ics", Failure::BadLink),
        ("https://calendar_example.com/a.ics", Failure::BadLink),
    ];
    for (link, failure) in links {
        let mut fixture = Fixture::new();
        fixture.subscribe("Werk", link);
        fixture.feeds.run(now(), false);
        let reports = fixture.collect(1, now());
        assert_eq!(reports[0].settled, Settled::Failed(failure), "{link}");
        assert!(fixture.network.asked().is_empty(), "{link}");
        fixture.feeds.finish();
    }
}
