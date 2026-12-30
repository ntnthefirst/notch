//! The policy and what a fetch does to a calendar, without a thread.

use super::testing::{answer, feed, fresh, not_modified};
use super::*;
use crate::calendar::date::{Span, Timestamp};
use crate::calendar::limits::{
    MAX_VALIDATOR_BYTES, SYNC_INTERVAL_MINUTES, SYNC_RETRY_MAX_MINUTES, SYNC_RETRY_MINUTES,
};
use crate::calendar::store::Store;
use crate::calendar::testing::utc;
use crate::net::{FetchError, FollowError, UrlError};
use crate::platform::protect::SecretLink;
use crate::strings::Lang;

fn now() -> Timestamp {
    utc(2026, 3, 4, 9, 0)
}

fn after(minutes: i64) -> Timestamp {
    now().plus(Span::minutes(minutes))
}

fn tried(failures: u32) -> FeedState {
    FeedState {
        tried: Some(now()),
        fetched: (failures == 0).then(now),
        failures,
        ..FeedState::default()
    }
}

#[test]
fn a_calendar_is_fetched_at_once_and_then_every_interval() {
    assert_eq!(due(&FeedState::default(), now(), false), Due::Now);
    let state = tried(0);
    let next = after(SYNC_INTERVAL_MINUTES);
    assert_eq!(due(&state, now(), false), Due::At(next));
    assert_eq!(
        due(&state, after(SYNC_INTERVAL_MINUTES - 1), false),
        Due::At(next)
    );
    assert_eq!(due(&state, next, false), Due::Now);
    assert_eq!(due(&state, after(10_000), false), Due::Now);
}

#[test]
fn failures_are_retried_later_each_time_up_to_a_cap() {
    let minutes = |failures: u32| backoff(failures).as_seconds() / 60;
    assert_eq!(minutes(1), SYNC_RETRY_MINUTES);
    assert_eq!(minutes(2), SYNC_RETRY_MINUTES * 2);
    assert_eq!(minutes(3), SYNC_RETRY_MINUTES * 4);
    assert_eq!(minutes(4), SYNC_RETRY_MINUTES * 8);
    for failures in 1..200 {
        assert!(minutes(failures) <= SYNC_RETRY_MAX_MINUTES);
        assert!(minutes(failures + 1) >= minutes(failures));
    }
    assert_eq!(minutes(40), SYNC_RETRY_MAX_MINUTES);
    assert_eq!(minutes(u32::MAX), SYNC_RETRY_MAX_MINUTES);
    // The first retry comes sooner than a regular refresh.
    const { assert!(SYNC_RETRY_MINUTES < SYNC_INTERVAL_MINUTES) };

    assert_eq!(
        due(&tried(1), now(), false),
        Due::At(after(SYNC_RETRY_MINUTES))
    );
    assert_eq!(
        due(&tried(3), after(SYNC_RETRY_MINUTES * 4), false),
        Due::Now
    );
    assert_eq!(
        due(&tried(99), after(SYNC_RETRY_MAX_MINUTES - 1), false),
        Due::At(after(SYNC_RETRY_MAX_MINUTES))
    );
}

#[test]
fn a_refresh_the_user_asked_for_does_not_wait() {
    let asked = |mut state: FeedState| {
        state.asked = true;
        state
    };
    assert_eq!(due(&asked(tried(0)), now(), false), Due::Now);
    assert_eq!(due(&asked(tried(50)), now(), false), Due::Now);
    assert_eq!(due(&asked(tried(0)), now(), true), Due::Now);
    // But not twice at the same time.
    let mut busy = asked(tried(0));
    busy.busy = true;
    assert_eq!(due(&busy, now(), false), Due::Waiting);
    assert_eq!(due(&busy, after(100_000), false), Due::Waiting);
}

#[test]
fn nothing_is_fetched_while_the_battery_is_saved() {
    assert_eq!(due(&FeedState::default(), now(), true), Due::Waiting);
    assert_eq!(due(&tried(0), after(100_000), true), Due::Waiting);
    assert_eq!(due(&tried(3), after(100_000), true), Due::Waiting);
}

#[test]
fn a_clock_that_was_set_back_does_not_put_a_refresh_off() {
    let state = tried(0);
    assert_eq!(due(&state, after(-1), false), Due::Now);
    assert_eq!(due(&state, after(-1_000_000), false), Due::Now);
}

#[test]
fn the_timer_is_set_for_the_first_calendar_that_is_due() {
    let none: [FeedState; 0] = [];
    assert_eq!(wake(&none, now(), false), None);
    let busy = FeedState {
        busy: true,
        ..FeedState::default()
    };
    assert_eq!(wake([&busy], now(), false), None);
    let states = [tried(0), tried(2), busy, tried(1)];
    assert_eq!(wake(&states, now(), false), Some(after(SYNC_RETRY_MINUTES)));
    assert_eq!(wake(&states, now(), true), None);
    // One that is due already wakes the caller now.
    let states = [tried(0), FeedState::default()];
    assert_eq!(wake(&states, now(), false), Some(now()));
}

fn subscribed() -> (Store, u32) {
    let mut store = Store::new();
    let calendar = store.subscribe("Werk", 1).unwrap();
    (store, calendar)
}

fn titles(store: &Store) -> Vec<&str> {
    let events = store
        .subscriptions()
        .iter()
        .flat_map(|calendar| calendar.events.iter());
    events.map(|event| event.summary.as_str()).collect()
}

#[test]
fn a_fresh_feed_replaces_the_events_and_is_remembered_by_its_version() {
    let (mut store, calendar) = subscribed();
    let mut state = FeedState {
        busy: true,
        asked: true,
        failures: 4,
        ..FeedState::default()
    };
    let outcome = read(
        Ok(fresh(
            "Standup",
            Some("\"v1\""),
            Some("Wed, 04 Mar 2026 08:00:00 GMT"),
        )),
        |_| {},
    );
    assert_eq!(
        settle(&mut state, &mut store, calendar, outcome, now()),
        Settled::Updated
    );
    assert_eq!(titles(&store), ["Standup"]);
    let expected = FeedState {
        tried: Some(now()),
        fetched: Some(now()),
        failures: 0,
        etag: Some("\"v1\"".to_owned()),
        modified: Some("Wed, 04 Mar 2026 08:00:00 GMT".to_owned()),
        asked: false,
        busy: false,
    };
    assert_eq!(state, expected);

    // Unchanged: the events and the version stay.
    state.busy = true;
    let later = after(SYNC_INTERVAL_MINUTES);
    let unchanged = read(Ok(not_modified()), |_| {});
    assert_eq!(
        settle(&mut state, &mut store, calendar, unchanged, later),
        Settled::Unchanged
    );
    assert_eq!(titles(&store), ["Standup"]);
    assert_eq!(state.fetched, Some(later));
    assert_eq!(state.etag.as_deref(), Some("\"v1\""));

    // A fresh feed without a version forgets the old one.
    let outcome = read(Ok(fresh("Retro", None, None)), |_| {});
    assert_eq!(
        settle(&mut state, &mut store, calendar, outcome, later),
        Settled::Updated
    );
    assert_eq!(titles(&store), ["Retro"]);
    assert_eq!((state.etag, state.modified), (None, None));
}

#[test]
fn a_failure_keeps_the_events_and_counts() {
    let (mut store, calendar) = subscribed();
    let mut state = FeedState::default();
    let outcome = read(Ok(fresh("Standup", Some("v1"), None)), |_| {});
    settle(&mut state, &mut store, calendar, outcome, now());

    for (round, failure) in [Failure::Offline, Failure::Timeout].into_iter().enumerate() {
        state.busy = true;
        let at = after(round as i64 + 1);
        let settled = settle(
            &mut state,
            &mut store,
            calendar,
            read(Err(failure), |_| {}),
            at,
        );
        assert_eq!(settled, Settled::Failed(failure));
        assert_eq!(state.failures, round as u32 + 1);
        assert_eq!(state.tried, Some(at));
        assert!(!state.busy);
    }
    assert_eq!(state.fetched, Some(now()));
    assert_eq!(state.etag.as_deref(), Some("v1"));
    assert_eq!(titles(&store), ["Standup"]);
}

#[test]
fn a_feed_for_a_calendar_that_is_gone_is_dropped() {
    let (mut store, calendar) = subscribed();
    store.unsubscribe(calendar).unwrap();
    let mut state = FeedState::default();
    let outcome = read(Ok(fresh("Standup", None, None)), |_| {});
    assert_eq!(
        settle(&mut state, &mut store, calendar, outcome, now()),
        Settled::Removed
    );
    assert!(store.subscriptions().is_empty());
}

#[test]
fn what_a_fetch_gave_is_read_into_an_outcome() {
    let failures = [
        (FetchError::Unreachable, Failure::Offline),
        (FetchError::Timeout, Failure::Timeout),
        (FetchError::TooLarge, Failure::TooLarge),
        (FetchError::Insecure, Failure::NotSecure),
        (FetchError::Local, Failure::Local),
        (FetchError::Failed, Failure::Other),
    ];
    for (error, failure) in failures {
        let error = FollowError::Fetch(error);
        assert_eq!(
            read(Err(error.into()), |_| panic!("nothing to keep")),
            Outcome::Failed(failure)
        );
    }
    let statuses = [
        (401, Failure::Gone),
        (403, Failure::Gone),
        (404, Failure::Gone),
        (410, Failure::Gone),
        (204, Failure::Server),
        (429, Failure::Server),
        (500, Failure::Server),
        (503, Failure::Server),
    ];
    for (status, failure) in statuses {
        assert_eq!(
            read(Ok(answer(status)), |_| panic!("nothing to keep")),
            Outcome::Failed(failure),
            "{status}"
        );
    }
    let mut page = fresh("", Some("v1"), None);
    page.body = b"<html>Sign in</html>".to_vec();
    let outcome = read(Ok(page), |_| panic!("a page is not kept"));
    assert_eq!(outcome, Outcome::Failed(Failure::NotACalendar));

    // A feed that reads as a calendar is handed on to be kept, as it came.
    let mut kept = Vec::new();
    let outcome = read(Ok(fresh("Standup", None, None)), |body| {
        kept = body.to_vec()
    });
    assert!(matches!(outcome, Outcome::Fresh { .. }));
    assert_eq!(kept, feed("Standup"));
}

#[test]
fn a_server_that_sends_on_to_where_the_app_will_not_go_is_a_failure() {
    assert_eq!(Failure::from(FollowError::Redirect), Failure::NotSecure);
    assert_eq!(
        Failure::from(FollowError::TooManyRedirects),
        Failure::Server
    );
}

#[test]
fn a_link_the_app_will_not_ask_is_a_failure_that_says_why() {
    let reasons = [
        (UrlError::Local, Failure::Local),
        (UrlError::NotHttps, Failure::NotSecure),
        (UrlError::TooLong, Failure::BadLink),
        (UrlError::Credentials, Failure::BadLink),
        (UrlError::BadHost, Failure::BadLink),
        (UrlError::BadPort, Failure::BadLink),
        (UrlError::BadCharacter, Failure::BadLink),
        (UrlError::Fragment, Failure::BadLink),
        (UrlError::Dots, Failure::BadLink),
    ];
    for (reason, failure) in reasons {
        assert_eq!(Failure::from(reason), failure, "{reason:?}");
    }
}

#[test]
fn a_version_that_could_start_a_header_is_not_remembered() {
    let long = "v".repeat(MAX_VALIDATOR_BYTES + 1);
    let fits = "v".repeat(MAX_VALIDATOR_BYTES);
    let cases = [
        ("\"v1\"", Some("\"v1\"")),
        ("  W/\"v 1\"  ", Some("W/\"v 1\"")),
        (fits.as_str(), Some(fits.as_str())),
        ("", None),
        ("   ", None),
        ("v1\r\nCookie: stolen", None),
        ("v1\nX: y", None),
        ("v\t1", None),
        ("v\u{e9}", None),
        ("v\u{0}", None),
        (long.as_str(), None),
    ];
    for (given, kept) in cases {
        let outcome = read(Ok(fresh("Standup", Some(given), Some(given))), |_| {});
        let Outcome::Fresh { etag, modified, .. } = outcome else {
            panic!("a feed");
        };
        assert_eq!(etag.as_deref(), kept, "{given:?}");
        assert_eq!(modified.as_deref(), kept, "{given:?}");
    }
}

#[test]
fn every_failure_has_a_sentence_without_a_link() {
    let failures = [
        Failure::Offline,
        Failure::Timeout,
        Failure::TooLarge,
        Failure::NotSecure,
        Failure::Local,
        Failure::BadLink,
        Failure::Gone,
        Failure::Server,
        Failure::NotACalendar,
        Failure::Other,
    ];
    let mut seen = Vec::new();
    for failure in failures {
        for lang in [Lang::Nl, Lang::En] {
            let sentence = failure.sentence(lang);
            assert!(!sentence.is_empty());
            assert!(!sentence.contains("://"), "{sentence}");
            assert!(!sentence.contains('{'), "{sentence}");
            assert!(!seen.contains(&sentence), "{sentence} twice");
            seen.push(sentence);
        }
    }
}

#[test]
fn jobs_and_answers_stay_out_of_debug_output() {
    let job = Job {
        calendar: 1,
        ticket: 1,
        link: SecretLink::new("https://calendar.example.com/private/basic.ics").unwrap(),
        etag: Some("v1".to_owned()),
        modified: None,
    };
    let shown = format!("{job:?}");
    assert!(!shown.contains("example"), "{shown}");
    assert!(!shown.contains("private"), "{shown}");

    let shown = format!("{:?}", fresh("Geheim overleg", Some("v1"), None));
    assert!(!shown.contains("Geheim"), "{shown}");
    let shown = format!(
        "{:?}",
        read(Ok(fresh("Geheim overleg", None, None)), |_| {})
    );
    assert!(!shown.contains("Geheim"), "{shown}");
}
