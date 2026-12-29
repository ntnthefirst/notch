mod clients;
mod events;
mod questions;

use super::*;
use crate::theme::ai as limits;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};

const START: u64 = 1_000_000;

fn hook(session: &str, cwd: &str, change: Change) -> SessionReport {
    SessionReport {
        tool: Some(Tool::ClaudeCode),
        session: session.to_owned(),
        cwd: cwd.to_owned(),
        change,
        message: None,
    }
}

fn said(mut report: SessionReport, message: &str) -> SessionReport {
    report.message = Some(message.to_owned());
    report
}

fn client(id: &str, cwd: &str) -> Client {
    Client {
        id: id.to_owned(),
        tool: Some(Tool::ClaudeCode),
        cwd: cwd.to_owned(),
    }
}

fn states(hub: &Hub, now_ms: u64) -> Vec<(String, State)> {
    hub.sessions(now_ms)
        .into_iter()
        .map(|session| (session.project, session.state))
        .collect()
}

#[test]
fn an_empty_hub_shows_nothing() {
    let hub = Hub::new();
    assert!(hub.sessions(START).is_empty());
    assert!(hub.questions(START).is_empty());
    assert!(hub.notices(START).is_empty());
}

#[test]
fn a_session_that_only_opened_is_not_shown_yet() {
    let mut hub = Hub::new();
    hub.report(&hook("s1", r"C:\code\notch", Change::Opened), START);
    assert!(hub.sessions(START).is_empty());

    hub.report(
        &said(hook("s1", r"C:\code\notch", Change::Prompt), "Fix the test"),
        START + 5 * SECOND_MS,
    );
    let sessions = hub.sessions(START + 8 * SECOND_MS);
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].tool, Some(Tool::ClaudeCode));
    assert_eq!(sessions[0].project, "notch");
    assert_eq!(sessions[0].state, State::Working);
    assert_eq!(sessions[0].message, "Fix the test");
    assert_eq!(sessions[0].started_ms, START);
    assert_eq!(sessions[0].elapsed_ms, 3 * SECOND_MS);
}

#[test]
fn sessions_that_wait_for_the_user_come_first() {
    let mut hub = Hub::new();
    hub.report(&hook("a", r"C:\code\alpha", Change::Prompt), START);
    hub.report(&hook("b", r"C:\code\beta", Change::Prompt), START + 1);
    hub.report(&hook("c", r"C:\code\gamma", Change::Prompt), START + 2);
    hub.report(&hook("d", r"C:\code\delta", Change::Prompt), START + 3);
    hub.report(
        &hook("b", r"C:\code\beta", Change::State(State::Done)),
        START + 10,
    );
    hub.report(
        &hook("d", r"C:\code\delta", Change::State(State::Waiting)),
        START + 20,
    );
    hub.report(
        &hook("c", r"C:\code\gamma", Change::State(State::Waiting)),
        START + 30,
    );
    assert_eq!(
        states(&hub, START + 40),
        [
            ("delta".to_owned(), State::Waiting),
            ("gamma".to_owned(), State::Waiting),
            ("alpha".to_owned(), State::Working),
            ("beta".to_owned(), State::Done),
        ]
    );
}

#[test]
fn of_two_finished_sessions_the_latest_comes_first() {
    let mut hub = Hub::new();
    for (name, at) in [("old", 0), ("new", 50)] {
        let cwd = format!(r"C:\code\{name}");
        hub.report(&hook(name, &cwd, Change::Prompt), START + at);
        hub.report(
            &hook(name, &cwd, Change::State(State::Done)),
            START + at + 5,
        );
    }
    let order: Vec<String> = hub
        .sessions(START + 100)
        .into_iter()
        .map(|s| s.project)
        .collect();
    assert_eq!(order, ["new", "old"]);
}

#[test]
fn the_order_does_not_change_while_sessions_keep_working() {
    let mut hub = Hub::new();
    hub.report(&hook("a", r"C:\code\alpha", Change::Prompt), START);
    hub.report(&hook("b", r"C:\code\beta", Change::Prompt), START + 1);
    for step in 0..20 {
        let who = if step % 2 == 0 { "b" } else { "a" };
        let cwd = if who == "a" {
            r"C:\code\alpha"
        } else {
            r"C:\code\beta"
        };
        hub.report(
            &hook(who, cwd, Change::State(State::Working)),
            START + 10 + step,
        );
        let order: Vec<String> = hub
            .sessions(START + 10 + step)
            .into_iter()
            .map(|s| s.project)
            .collect();
        assert_eq!(order, ["alpha", "beta"]);
    }
}

#[test]
fn elapsed_counts_the_turn_across_a_wait_and_restarts_on_a_new_prompt() {
    let mut hub = Hub::new();
    let cwd = r"C:\code\notch";
    hub.report(&hook("s", cwd, Change::Prompt), START);
    hub.report(
        &hook("s", cwd, Change::State(State::Waiting)),
        START + MINUTE_MS,
    );
    let waiting = hub.sessions(START + MINUTE_MS + 20 * SECOND_MS);
    assert_eq!(waiting[0].state, State::Waiting);
    assert_eq!(waiting[0].elapsed_ms, 20 * SECOND_MS);

    hub.report(
        &hook("s", cwd, Change::State(State::Working)),
        START + 2 * MINUTE_MS,
    );
    let working = hub.sessions(START + 3 * MINUTE_MS);
    assert_eq!(working[0].elapsed_ms, 3 * MINUTE_MS);

    hub.report(
        &hook("s", cwd, Change::State(State::Done)),
        START + 4 * MINUTE_MS,
    );
    assert_eq!(hub.sessions(START + 5 * MINUTE_MS)[0].elapsed_ms, MINUTE_MS);

    hub.report(&hook("s", cwd, Change::Prompt), START + 6 * MINUTE_MS);
    let again = hub.sessions(START + 6 * MINUTE_MS + SECOND_MS);
    assert_eq!(again[0].state, State::Working);
    assert_eq!(again[0].elapsed_ms, SECOND_MS);
    assert_eq!(again[0].started_ms, START);
}

#[test]
fn a_prompt_starts_a_new_turn_even_when_the_last_one_never_said_it_ended() {
    let mut hub = Hub::new();
    let cwd = r"C:\code\notch";
    hub.report(&hook("s", cwd, Change::Prompt), START);
    hub.report(&hook("s", cwd, Change::Prompt), START + 10 * MINUTE_MS);
    assert_eq!(
        hub.sessions(START + 11 * MINUTE_MS)[0].elapsed_ms,
        MINUTE_MS
    );
}

#[test]
fn an_idle_tool_ends_a_turn_that_still_counted_as_working() {
    let mut hub = Hub::new();
    let cwd = r"C:\code\notch";
    hub.report(&hook("s", cwd, Change::Prompt), START);
    hub.report(&hook("s", cwd, Change::Idle), START + MINUTE_MS);
    assert_eq!(
        states(&hub, START + MINUTE_MS),
        [("notch".to_owned(), State::Done)]
    );

    // Idle says nothing about a session that waits for the user.
    hub.report(
        &hook("s", cwd, Change::State(State::Waiting)),
        START + 2 * MINUTE_MS,
    );
    hub.report(&hook("s", cwd, Change::Idle), START + 3 * MINUTE_MS);
    assert_eq!(
        states(&hub, START + 3 * MINUTE_MS),
        [("notch".to_owned(), State::Waiting)]
    );
}

#[test]
fn the_last_message_is_one_short_line_and_survives_silent_reports() {
    let mut hub = Hub::new();
    let cwd = r"C:\code\notch";
    let long = format!("first line\nsecond\tline {}", "x".repeat(5_000));
    hub.report(&said(hook("s", cwd, Change::Prompt), &long), START);
    let message = hub.sessions(START)[0].message.clone();
    assert!(message.starts_with("first line second line xxx"));
    assert_eq!(message.chars().count(), limits::MESSAGE_MAX_CHARS);

    hub.report(&hook("s", cwd, Change::State(State::Working)), START + 1);
    hub.report(
        &said(hook("s", cwd, Change::State(State::Working)), "  "),
        START + 2,
    );
    assert_eq!(hub.sessions(START + 2)[0].message, message);
}

#[test]
fn an_ended_session_is_gone_at_once() {
    let mut hub = Hub::new();
    hub.report(&hook("s", r"C:\code\notch", Change::Prompt), START);
    hub.report(&hook("other", r"C:\code\other", Change::Prompt), START);
    hub.report(&hook("s", r"C:\code\notch", Change::Ended), START + 1);
    assert_eq!(
        states(&hub, START + 1),
        [("other".to_owned(), State::Working)]
    );
    // Ending a session nobody knows does nothing.
    hub.report(&hook("never", r"C:\code\x", Change::Ended), START + 2);
    assert_eq!(hub.sessions(START + 2).len(), 1);
}

#[test]
fn stale_sessions_expire_each_state_after_its_own_time() {
    let mut hub = Hub::new();
    hub.report(&hook("w", r"C:\code\working", Change::Prompt), START);
    hub.report(&hook("d", r"C:\code\done", Change::Prompt), START);
    hub.report(
        &hook("d", r"C:\code\done", Change::State(State::Done)),
        START,
    );
    hub.report(
        &hook("q", r"C:\code\waiting", Change::State(State::Waiting)),
        START,
    );

    let just_before = START + limits::SESSION_DONE_EXPIRY_MS - 1;
    assert_eq!(hub.sessions(just_before).len(), 3);
    let after_done = START + limits::SESSION_DONE_EXPIRY_MS;
    assert_eq!(
        states(&hub, after_done),
        [
            ("waiting".to_owned(), State::Waiting),
            ("working".to_owned(), State::Working)
        ]
    );
    let after_working = START + limits::SESSION_WORKING_EXPIRY_MS;
    assert_eq!(
        states(&hub, after_working),
        [("waiting".to_owned(), State::Waiting)]
    );
    assert!(
        hub.sessions(START + limits::SESSION_WAITING_EXPIRY_MS)
            .is_empty()
    );

    // The view already hid them; a tick also frees them.
    hub.tick(START + limits::SESSION_WAITING_EXPIRY_MS);
    hub.report(
        &hook("d", r"C:\code\done", Change::State(State::Done)),
        START + limits::SESSION_WAITING_EXPIRY_MS,
    );
    assert_eq!(
        hub.sessions(START + limits::SESSION_WAITING_EXPIRY_MS)[0].started_ms,
        START + limits::SESSION_WAITING_EXPIRY_MS
    );
}

#[test]
fn hearing_from_a_session_keeps_it_alive() {
    let mut hub = Hub::new();
    let cwd = r"C:\code\notch";
    hub.report(&hook("s", cwd, Change::Prompt), START);
    let later = START + limits::SESSION_WORKING_EXPIRY_MS - 1;
    hub.report(&hook("s", cwd, Change::State(State::Working)), later);
    assert_eq!(
        hub.sessions(later + limits::SESSION_WORKING_EXPIRY_MS - 1)
            .len(),
        1
    );
}

#[test]
fn the_number_of_sessions_is_bounded_and_the_stalest_makes_room() {
    let mut hub = Hub::new();
    for number in 0..limits::SESSIONS_MAX as u64 + 5 {
        let cwd = format!(r"C:\code\p{number}");
        hub.report(
            &hook(&format!("s{number}"), &cwd, Change::Prompt),
            START + number,
        );
    }
    let sessions = hub.sessions(START + 100);
    assert_eq!(sessions.len(), limits::SESSIONS_MAX);
    assert_eq!(sessions[0].project, "p5");
}

#[test]
fn reports_with_an_unusable_session_id_are_ignored() {
    let mut hub = Hub::new();
    for bad in [
        "",
        "has space",
        "line\nbreak",
        &"x".repeat(limits::ID_MAX_CHARS + 1),
    ] {
        hub.report(&hook(bad, r"C:\code\notch", Change::Prompt), START);
    }
    assert!(hub.sessions(START).is_empty());
}
