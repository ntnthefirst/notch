use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;

use super::*;

const SOON: Duration = Duration::from_millis(40);
const AMPLE: Duration = Duration::from_secs(5);
/// Longer than any computer needs for a step of these tests, however
/// busy it is. Where a test says that something does not wait, it means
/// this long: running out shows a wait that should not be there, and no
/// slow machine runs out by itself.
const PATIENCE: Duration = Duration::from_secs(120);

/// A pipe name no other test and no real instance uses.
fn unique_name(tag: &str) -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    format!(
        r"\\.\pipe\Notch.UnitTest.Pipe.{tag}.{}.{number}",
        std::process::id()
    )
}

#[test]
fn bytes_go_both_ways_between_a_listener_and_a_client() {
    let name = unique_name("both-ways");
    let listener = listen(&name).unwrap();
    let client = thread::spawn(move || {
        let pipe = connect(&name, AMPLE).unwrap();
        assert_eq!(pipe.write(b"ping", AMPLE).unwrap(), 4);
        let mut answer = [0_u8; 16];
        let read = pipe.read(&mut answer, AMPLE).unwrap();
        answer[..read].to_vec()
    });

    let connected = listener.accept().unwrap();
    let mut request = [0_u8; 16];
    let read = connected.pipe().read(&mut request, AMPLE).unwrap();
    assert_eq!(&request[..read], b"ping");
    connected.pipe().write(b"pong", AMPLE).unwrap();
    assert_eq!(client.join().unwrap(), b"pong");
}

#[test]
fn a_pipe_nobody_serves_is_not_found_at_once() {
    // The time it is given is the time it would wait for a busy pipe.
    let started = Instant::now();
    let error = connect(&unique_name("nobody"), PATIENCE).unwrap_err();
    assert!(matches!(error, PipeError::NotFound), "{error:?}");
    assert!(started.elapsed() < PATIENCE);
}

#[test]
fn a_name_can_be_served_only_once() {
    let name = unique_name("once");
    let _first = listen(&name).unwrap();
    let error = listen(&name).unwrap_err();
    assert!(matches!(error, PipeError::Taken), "{error:?}");
}

#[test]
fn the_name_is_free_again_after_the_listener_is_gone() {
    let name = unique_name("again");
    drop(listen(&name).unwrap());
    assert!(matches!(
        connect(&name, SOON).unwrap_err(),
        PipeError::NotFound
    ));
    listen(&name).unwrap();
}

#[test]
fn a_silent_peer_costs_the_timeout_and_no_more() {
    let name = unique_name("silent");
    let listener = listen(&name).unwrap();
    let client = connect(&name, PATIENCE).unwrap();
    let connected = listener.accept().unwrap();

    let started = Instant::now();
    let mut buffer = [0_u8; 8];
    let error = connected.pipe().read(&mut buffer, SOON).unwrap_err();
    assert!(matches!(error, PipeError::TimedOut), "{error:?}");
    // Windows may end a wait one tick of its clock, some 16 ms, before
    // the time is up. So the wait is held to having waited, not to the
    // millisecond.
    assert!(started.elapsed() >= SOON / 2);
    assert!(started.elapsed() < PATIENCE);

    // The pipe is still good after a wait that was given up.
    client.write(b"late", PATIENCE).unwrap();
    let read = connected.pipe().read(&mut buffer, PATIENCE).unwrap();
    assert_eq!(&buffer[..read], b"late");
}

#[test]
fn what_was_written_can_still_be_read_after_the_writer_left() {
    let name = unique_name("left");
    let listener = listen(&name).unwrap();
    let client = connect(&name, AMPLE).unwrap();
    let connected = listener.accept().unwrap();
    client.write(b"bye", AMPLE).unwrap();
    drop(client);

    let mut buffer = [0_u8; 8];
    let read = connected.pipe().read(&mut buffer, AMPLE).unwrap();
    assert_eq!(&buffer[..read], b"bye");
    let error = connected.pipe().read(&mut buffer, AMPLE).unwrap_err();
    assert!(matches!(error, PipeError::Closed), "{error:?}");
    let error = connected.pipe().write(b"anyone?", AMPLE).unwrap_err();
    assert!(matches!(error, PipeError::Closed), "{error:?}");
}

#[test]
fn a_second_client_waits_its_turn_and_gives_up_in_time() {
    let name = unique_name("busy");
    let listener = listen(&name).unwrap();
    let first = connect(&name, AMPLE).unwrap();
    let connected = listener.accept().unwrap();

    let started = Instant::now();
    let error = connect(&name, SOON).unwrap_err();
    assert!(matches!(error, PipeError::Busy), "{error:?}");
    assert!(started.elapsed() < PATIENCE);

    // Once the first client is let go, the next one gets in.
    drop(first);
    drop(connected);
    let name_for_client = name.clone();
    let second = thread::spawn(move || {
        let pipe = connect(&name_for_client, AMPLE).unwrap();
        pipe.write(b"2", AMPLE).unwrap();
    });
    let connected = listener.accept().unwrap();
    let mut buffer = [0_u8; 1];
    assert_eq!(connected.pipe().read(&mut buffer, AMPLE).unwrap(), 1);
    second.join().unwrap();
}

#[test]
fn waiting_for_a_client_can_be_called_off_from_another_thread() {
    let listener = listen(&unique_name("stop")).unwrap();
    let stopper = listener.stopper().unwrap();
    assert!(!listener.stopped(Duration::ZERO));
    let waiting = thread::spawn(move || {
        let error = listener.accept().unwrap_err();
        assert!(matches!(error, PipeError::Stopped), "{error:?}");
        assert!(listener.stopped(Duration::ZERO));
    });
    thread::sleep(SOON);
    stopper.stop();
    waiting.join().unwrap();
}

#[test]
fn the_pipe_belongs_to_the_current_user() {
    let name = unique_name("owner");
    let listener = listen(&name).unwrap();
    let owner = identity::owner_sid(listener.pipe.raw()).unwrap();
    assert_eq!(owner, identity::user_sid().unwrap());
}

#[test]
fn durations_round_up_and_never_mean_forever() {
    assert_eq!(millis(Duration::ZERO), 0);
    assert_eq!(millis(Duration::from_micros(1)), 1);
    assert_eq!(millis(Duration::from_millis(40)), 40);
    assert_eq!(millis(Duration::from_secs(1_000_000)), 60_000);
    assert_ne!(millis(Duration::MAX), INFINITE);
}

#[test]
fn a_client_that_wrote_and_left_before_it_was_accepted_is_still_heard() {
    let name = unique_name("early");
    let listener = listen(&name).unwrap();
    let client = connect(&name, AMPLE).unwrap();
    client.write(b"note", AMPLE).unwrap();
    drop(client);

    let connected = listener.accept().unwrap();
    let mut buffer = [0_u8; 8];
    let read = connected.pipe().read(&mut buffer, AMPLE).unwrap();
    assert_eq!(&buffer[..read], b"note");
}

#[test]
fn a_pipe_exists_while_it_is_served_even_when_the_server_is_busy() {
    let name = unique_name("exists");
    assert!(!exists(&name));
    let listener = listen(&name).unwrap();
    assert!(exists(&name));
    let client = connect(&name, AMPLE).unwrap();
    let connected = listener.accept().unwrap();
    assert!(exists(&name));
    drop(connected);
    drop(client);
    assert!(exists(&name));
    drop(listener);
    assert!(!exists(&name));
}
