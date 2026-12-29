//! Tests for the session state machine. Time is whatever the test says.

use std::time::Duration;

use super::{Event, Limits, Refusal, Session, StopReason};

const LIMITS: Limits = Limits {
    max_connections: 3,
    head_timeout: Duration::from_secs(10),
    stall_timeout: Duration::from_secs(20),
    idle_stop: Duration::from_secs(600),
    max_file_bytes: 1_000,
    max_total_bytes: 2_500,
};

fn at(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

fn running() -> Session {
    let mut session = Session::new(LIMITS);
    session.start(true, at(0)).unwrap();
    session
}

#[test]
fn sharing_starts_only_while_its_page_is_showing() {
    let mut session = Session::new(LIMITS);
    assert!(!session.is_running());
    assert_eq!(session.open(at(0)), Err(Refusal::NotRunning));

    assert_eq!(session.start(false, at(0)), Err(Refusal::PageNotActive));
    assert!(!session.is_running());
    assert_eq!(session.open(at(0)), Err(Refusal::NotRunning));

    assert_eq!(session.start(true, at(0)), Ok(()));
    assert!(session.is_running());
    assert!(session.open(at(0)).is_ok());
}

#[test]
fn closing_the_page_stops_everything_at_once() {
    let mut session = running();
    let waiting = session.open(at(1)).unwrap();
    let busy = session.open(at(1)).unwrap();
    session.admitted(busy, at(1));
    session.transfer_started(busy, at(1));
    assert!(!session.is_expired(waiting, at(2)));
    assert!(!session.is_expired(busy, at(2)));

    session.stop(StopReason::PageClosed);
    assert!(!session.is_running());
    assert_eq!(session.open(at(2)), Err(Refusal::NotRunning));
    assert_eq!(session.reserve(busy, 1), Err(Refusal::NotRunning));
    // Every open connection is to be cut, however fresh.
    assert!(session.is_expired(waiting, at(2)));
    assert!(session.is_expired(busy, at(2)));
    assert_eq!(
        session.take_events(),
        [Event::Stopped(StopReason::PageClosed)]
    );

    // Stopping twice says so once.
    session.stop(StopReason::Idle);
    assert!(session.take_events().is_empty());
}

#[test]
fn connections_beyond_the_limit_are_refused() {
    let mut session = running();
    let first = session.open(at(0)).unwrap();
    let second = session.open(at(0)).unwrap();
    let third = session.open(at(0)).unwrap();
    assert_ne!(first, second);
    assert_ne!(second, third);
    assert_eq!(session.open(at(0)), Err(Refusal::TooManyConnections));

    session.close(second);
    let fourth = session.open(at(1)).unwrap();
    assert!(![first, second, third].contains(&fourth));
    assert_eq!(session.open(at(1)), Err(Refusal::TooManyConnections));

    // Closing something twice, or something unknown, changes nothing.
    session.close(second);
    assert_eq!(session.open(at(1)), Err(Refusal::TooManyConnections));
}

#[test]
fn a_request_head_has_a_fixed_time_to_arrive() {
    let mut session = running();
    let slow = session.open(at(100)).unwrap();
    assert!(!session.is_expired(slow, at(109)));
    assert!(session.is_expired(slow, at(110)));
}

#[test]
fn trickling_a_request_does_not_buy_more_time() {
    let mut session = running();
    let slow = session.open(at(0)).unwrap();
    // One byte every second, for as long as it likes.
    for second in 1..10 {
        session.progress(slow, at(second));
        assert!(!session.is_expired(slow, at(second)));
    }
    session.progress(slow, at(10));
    assert!(session.is_expired(slow, at(10)));
}

#[test]
fn a_transfer_lives_as_long_as_it_moves() {
    let mut session = running();
    let id = session.open(at(0)).unwrap();
    session.admitted(id, at(5));
    session.transfer_started(id, at(5));
    // Long past the head timeout, but still moving.
    for second in (10..200).step_by(15) {
        session.progress(id, at(second));
        assert!(!session.is_expired(id, at(second + 14)));
    }
    // Last progress was at 190.
    assert!(!session.is_expired(id, at(209)));
    assert!(session.is_expired(id, at(210)));
}

#[test]
fn each_connection_is_judged_on_its_own() {
    let mut session = running();
    let old = session.open(at(0)).unwrap();
    let fresh = session.open(at(8)).unwrap();
    assert!(session.is_expired(old, at(10)));
    assert!(!session.is_expired(fresh, at(10)));
}

#[test]
fn an_answered_request_that_stalls_is_dropped_too() {
    let mut session = running();
    let id = session.open(at(0)).unwrap();
    session.admitted(id, at(3));
    assert!(!session.is_expired(id, at(22)));
    assert!(session.is_expired(id, at(23)));
}

#[test]
fn an_idle_session_stops_by_itself() {
    let mut session = running();
    session.tick(at(599));
    assert!(session.is_running());
    session.tick(at(600));
    assert!(!session.is_running());
    assert_eq!(session.take_events(), [Event::Stopped(StopReason::Idle)]);
    // Time passing after that changes nothing more.
    session.tick(at(5_000));
    assert!(session.take_events().is_empty());
}

#[test]
fn a_visit_or_a_finished_transfer_restarts_the_idle_time() {
    let mut session = running();
    session.visited(at(500));
    session.tick(at(1_099));
    assert!(session.is_running());

    session.downloaded(0, at(1_000));
    session.tick(at(1_599));
    assert!(session.is_running());

    let id = session.open(at(1_500)).unwrap();
    session.admitted(id, at(1_500));
    session.reserve(id, 10).unwrap();
    session.received(id, "a.txt".to_owned(), at(1_500));
    session.close(id);
    session.tick(at(2_099));
    assert!(session.is_running());
    session.tick(at(2_100));
    assert!(!session.is_running());
}

#[test]
fn strangers_and_an_open_tab_do_not_keep_sharing_alive() {
    let mut session = running();
    for second in (0..600).step_by(5) {
        // A stranger without the token, and the page asking for its list.
        let stranger = session.open(at(second)).unwrap();
        let page = session.open(at(second)).unwrap();
        session.admitted(page, at(second));
        session.progress(page, at(second));
        session.tick(at(second));
        assert!(session.is_running(), "stopped early at {second}");
        session.close(stranger);
        session.close(page);
    }
    session.tick(at(600));
    assert!(!session.is_running());
}

#[test]
fn a_long_transfer_is_not_idle_while_it_moves() {
    let mut session = running();
    let id = session.open(at(0)).unwrap();
    session.admitted(id, at(0));
    session.transfer_started(id, at(0));
    for second in (10..3_000).step_by(10) {
        session.progress(id, at(second));
        session.tick(at(second));
    }
    assert!(session.is_running());

    // Once it stalls and is closed, the idle time runs from its last byte.
    session.close(id);
    session.tick(at(2_990 + 599));
    assert!(session.is_running());
    session.tick(at(2_990 + 600));
    assert!(!session.is_running());
}

#[test]
fn one_file_cannot_exceed_the_file_limit() {
    let mut session = running();
    let id = session.open(at(0)).unwrap();
    session.admitted(id, at(0));
    assert_eq!(session.reserve(id, 1_001), Err(Refusal::FileTooLarge));
    assert_eq!(session.reserve(id, u64::MAX), Err(Refusal::FileTooLarge));
    assert_eq!(session.reserve(id, 1_000), Ok(()));
}

#[test]
fn all_files_together_cannot_exceed_the_session_limit() {
    let mut session = running();
    let upload = |session: &mut Session, bytes: u64| {
        let id = session.open(at(0)).unwrap();
        session.admitted(id, at(0));
        let result = session.reserve(id, bytes);
        if result.is_ok() {
            session.received(id, format!("{bytes}.bin"), at(0));
        }
        session.close(id);
        result
    };
    assert_eq!(upload(&mut session, 1_000), Ok(()));
    assert_eq!(upload(&mut session, 1_000), Ok(()));
    // 500 are left.
    assert_eq!(upload(&mut session, 501), Err(Refusal::SessionFull));
    assert_eq!(upload(&mut session, 500), Ok(()));
    assert_eq!(upload(&mut session, 1), Err(Refusal::SessionFull));
    assert_eq!(upload(&mut session, 0), Ok(()));
}

#[test]
fn uploads_in_flight_count_and_failed_ones_give_their_room_back() {
    let mut session = running();
    let first = session.open(at(0)).unwrap();
    let second = session.open(at(0)).unwrap();
    let third = session.open(at(0)).unwrap();
    assert_eq!(session.reserve(first, 1_000), Ok(()));
    assert_eq!(session.reserve(second, 1_000), Ok(()));
    assert_eq!(session.reserve(third, 600), Err(Refusal::SessionFull));

    // The first one fails halfway: its connection closes without a file.
    session.close(first);
    assert_eq!(session.reserve(third, 600), Ok(()));

    // The second one succeeds: its bytes stay counted after it closes.
    session.received(second, "b.bin".to_owned(), at(1));
    session.close(second);
    session.close(third);
    let fourth = session.open(at(2)).unwrap();
    assert_eq!(session.reserve(fourth, 1_000), Ok(()));
    session.close(fourth);
    let fifth = session.open(at(2)).unwrap();
    assert_eq!(session.reserve(fifth, 1_000), Ok(()));
    session.received(fifth, "c.bin".to_owned(), at(3));
    let sixth = session.open(at(3)).unwrap();
    assert_eq!(session.reserve(sixth, 501), Err(Refusal::SessionFull));
}

#[test]
fn events_are_reported_once_and_in_order() {
    let mut session = running();
    let id = session.open(at(0)).unwrap();
    session.admitted(id, at(0));
    session.reserve(id, 42).unwrap();
    session.received(id, "photo (2).jpg".to_owned(), at(1));
    session.downloaded(3, at(2));
    session.stop(StopReason::PageClosed);

    let expected = [
        Event::FileReceived {
            name: "photo (2).jpg".to_owned(),
            bytes: 42,
        },
        Event::FileDownloaded { index: 3 },
        Event::Stopped(StopReason::PageClosed),
    ];
    assert_eq!(session.take_events(), expected);
    assert!(session.take_events().is_empty());
}

#[test]
fn a_new_start_begins_with_an_empty_count() {
    let mut session = running();
    let id = session.open(at(0)).unwrap();
    session.reserve(id, 1_000).unwrap();
    session.received(id, "a".to_owned(), at(0));
    session.close(id);
    session.stop(StopReason::PageClosed);

    session.start(true, at(10)).unwrap();
    for _ in 0..2 {
        let id = session.open(at(10)).unwrap();
        assert_eq!(session.reserve(id, 1_000), Ok(()));
        session.received(id, "b".to_owned(), at(10));
        session.close(id);
    }
}

#[test]
fn unknown_connections_are_ignored() {
    let mut session = running();
    let id = session.open(at(0)).unwrap();
    session.close(id);
    session.admitted(id, at(1));
    session.transfer_started(id, at(1));
    session.progress(id, at(1));
    session.received(id, "ghost".to_owned(), at(1));
    assert_eq!(session.reserve(id, 1), Err(Refusal::NotRunning));
    assert!(session.take_events().is_empty());
    // Whoever still holds on to it is told to let go.
    assert!(session.is_expired(id, at(1)));
}
