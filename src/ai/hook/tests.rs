use std::io::{self, Cursor};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, mpsc};

use super::*;
use crate::ipc::Response;
use crate::ipc::server::{Server, listen};

const AMPLE: Duration = Duration::from_secs(5);
/// Longer than any computer needs for one step, however busy it is, for
/// the tests that are about what arrives and not about how fast.
const PATIENCE: Duration = Duration::from_secs(120);
const BUDGET: Duration = Duration::from_millis(limits::HOOK_BUDGET_MS);

/// A payload the way Claude Code sends it, with the fields of `extra`.
fn claude(extra: &str) -> String {
    format!(
        r#"{{"session_id":"0c5f2a1e-7b1d-4e0a-9c55-aa01","transcript_path":"C:\\Users\\someone\\.claude\\projects\\x\\t.jsonl","cwd":"C:\\code\\notch","permission_mode":"default","hook_event_name":"X"{extra}}}"#
    )
}

fn reported(event: HookEvent, extra: &str) -> SessionReport {
    report(event, &claude(extra)).unwrap()
}

#[test]
fn the_words_on_the_command_line_name_every_event_once() {
    for event in HookEvent::ALL {
        assert_eq!(HookEvent::from_code(event.code()), Some(event));
    }
    for unknown in [
        "",
        "Stop",
        "stop ",
        "session_start",
        "subagent-stop",
        "--hook",
    ] {
        assert_eq!(HookEvent::from_code(unknown), None, "{unknown}");
    }
}

#[test]
fn a_session_of_claude_code_is_followed_from_start_to_end() {
    let start = reported(HookEvent::SessionStart, r#","source":"startup""#);
    assert_eq!(start.tool, Some(Tool::ClaudeCode));
    assert_eq!(start.session, "0c5f2a1e-7b1d-4e0a-9c55-aa01");
    assert_eq!(start.cwd, r"C:\code\notch");
    assert_eq!((start.change, start.message), (Change::Opened, None));

    let prompt = reported(HookEvent::PromptSubmit, r#","prompt":"Fix de test""#);
    assert_eq!(prompt.change, Change::Prompt);
    assert_eq!(prompt.message.as_deref(), Some("Fix de test"));

    for event in [HookEvent::PreToolUse, HookEvent::PostToolUse] {
        let tool = reported(
            event,
            r#","tool_name":"Bash","tool_input":{"command":"cargo test","message":"no"}"#,
        );
        assert_eq!(tool.change, Change::State(State::Working));
        // What a tool was given or gave back is nobody else's business.
        assert_eq!(tool.message, None);
    }

    let stop = reported(
        HookEvent::Stop,
        r#","stop_hook_active":false,"last_assistant_message":"Klaar, alles groen.""#,
    );
    assert_eq!(stop.change, Change::State(State::Done));
    assert_eq!(stop.message.as_deref(), Some("Klaar, alles groen."));

    let end = reported(HookEvent::SessionEnd, r#","reason":"exit""#);
    assert_eq!((end.change, end.message), (Change::Ended, None));
}

#[test]
fn a_notification_means_waiting_only_when_it_asks_for_the_user() {
    for kind in [
        "permission_prompt",
        "elicitation_dialog",
        "elicitation_url_dialog",
        "agent_needs_input",
    ] {
        let extra = format!(r#","message":"Mag ik Bash gebruiken?","notification_type":"{kind}""#);
        let asked = reported(HookEvent::Notification, &extra);
        assert_eq!(asked.change, Change::State(State::Waiting), "{kind}");
        assert_eq!(asked.message.as_deref(), Some("Mag ik Bash gebruiken?"));
    }
    let untyped = reported(HookEvent::Notification, r#","message":"Wacht op jou""#);
    assert_eq!(untyped.change, Change::State(State::Waiting));

    let idle = reported(
        HookEvent::Notification,
        r#","message":"Nog iets?","notification_type":"idle_prompt""#,
    );
    assert_eq!((idle.change, idle.message), (Change::Idle, None));

    for other in ["auth_success", "elicitation_complete", "something_new", ""] {
        let extra = format!(r#","message":"x","notification_type":"{other}""#);
        assert_eq!(
            report(HookEvent::Notification, &claude(&extra)),
            None,
            "{other}"
        );
    }
}

#[test]
fn a_finished_turn_of_codex_is_a_session_that_is_done() {
    let payload = r#"{"type":"agent-turn-complete","thread-id":"b5f6c1c2-1111-2222-3333-444455556666","turn-id":"12","cwd":"C:\\code\\api","input-messages":["Hernoem foo naar bar"],"last-assistant-message":"Hernoemd en getest."}"#;
    let done = report(HookEvent::CodexNotify, payload).unwrap();
    assert_eq!(done.tool, Some(Tool::Codex));
    assert_eq!(done.session, "b5f6c1c2-1111-2222-3333-444455556666");
    assert_eq!(done.cwd, r"C:\code\api");
    assert_eq!(done.change, Change::State(State::Done));
    assert_eq!(done.message.as_deref(), Some("Hernoemd en getest."));

    let other = payload.replace("agent-turn-complete", "approval-requested");
    assert_eq!(report(HookEvent::CodexNotify, &other), None);
    let untyped = payload.replace("\"type\"", "\"kind\"");
    assert_eq!(report(HookEvent::CodexNotify, &untyped), None);
    // The field names of one tool mean nothing in a payload of the other.
    assert_eq!(report(HookEvent::Stop, payload), None);
    assert_eq!(report(HookEvent::CodexNotify, &claude("")), None);
}

#[test]
fn a_payload_without_a_usable_session_reports_nothing() {
    let long = "x".repeat(limits::ID_MAX_CHARS + 1);
    for payload in [
        String::new(),
        "{}".to_owned(),
        "not json".to_owned(),
        r#"{"cwd":"C:\\code\\notch"}"#.to_owned(),
        r#"{"session_id":""}"#.to_owned(),
        r#"{"session_id":7}"#.to_owned(),
        r#"{"session_id":"has space"}"#.to_owned(),
        r#"{"session_id":"line\nbreak"}"#.to_owned(),
        format!(r#"{{"session_id":"{long}"}}"#),
        // Cut off inside the id: half an id is not an id.
        r#"{"session_id":"0c5f2a1e-7b1d"#.to_owned(),
    ] {
        for event in HookEvent::ALL {
            assert_eq!(report(event, &payload), None, "{payload:.40}");
        }
    }
}

#[test]
fn a_payload_that_was_cut_off_still_reports_what_it_had() {
    let whole = claude(&format!(r#","prompt":"{}""#, "lang ".repeat(40_000)));
    let cut = &whole[..limits::HOOK_PAYLOAD_MAX_BYTES];
    let prompt = report(HookEvent::PromptSubmit, cut).unwrap();
    assert_eq!(prompt.cwd, r"C:\code\notch");
    let message = prompt.message.unwrap();
    assert_eq!(message.chars().count(), limits::HOOK_FIELD_MAX_CHARS);
    assert!(message.starts_with("lang lang "));

    // Cut off inside the folder: better no folder than a wrong one.
    let inside_cwd = &whole[..whole.find("code").unwrap() + 2];
    let start = report(HookEvent::SessionStart, inside_cwd).unwrap();
    assert_eq!(start.cwd, "");
}

fn unique_endpoint(tag: &str) -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    format!(
        r"\\.\pipe\Notch.UnitTest.Hook.{tag}.{}.{number}",
        std::process::id()
    )
}

/// A panel that passes on what hooks report.
fn panel(endpoint: &str) -> (Server, Receiver<Request>) {
    let (seen, requests) = mpsc::channel();
    let server = Server::spawn(listen(endpoint).unwrap(), move |request| {
        let _ = seen.send(request);
        Response::Done
    })
    .unwrap();
    (server, requests)
}

fn stdin_with(payload: String) -> Payload {
    Payload::from_reader(move || Box::new(Cursor::new(payload.into_bytes())))
}

#[test]
fn a_hook_tells_the_panel_and_does_not_wait_for_an_answer() {
    let endpoint = unique_endpoint("tell");
    let (_server, requests) = panel(&endpoint);
    let payload = claude(r#","last_assistant_message":"Klaar.""#);
    deliver(
        &endpoint,
        HookEvent::Stop,
        stdin_with(payload.clone()),
        AMPLE,
    );
    let Request::Session(told) = requests.recv_timeout(AMPLE).unwrap() else {
        panic!("not a report");
    };
    assert_eq!(Some(told), report(HookEvent::Stop, &payload));

    let codex = r#"{"type":"agent-turn-complete","thread-id":"t-1","cwd":"C:\\x"}"#;
    deliver(
        &endpoint,
        HookEvent::CodexNotify,
        Payload::Given(codex.to_owned()),
        AMPLE,
    );
    let Request::Session(told) = requests.recv_timeout(AMPLE).unwrap() else {
        panic!("not a report");
    };
    assert_eq!(told.session, "t-1");
}

#[test]
fn without_a_panel_a_hook_is_gone_at_once_and_reads_nothing() {
    let opened = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&opened);
    let payload = Payload::from_reader(move || {
        flag.store(true, Ordering::SeqCst);
        Box::new(io::empty())
    });
    let started = Instant::now();
    deliver(&unique_endpoint("absent"), HookEvent::Stop, payload, AMPLE);
    assert!(started.elapsed() < Duration::from_millis(250));
    assert!(!opened.load(Ordering::SeqCst));
}

#[test]
fn a_payload_that_does_not_come_costs_the_budget_and_no_more() {
    struct Never;
    impl Read for Never {
        fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
            thread::sleep(Duration::from_secs(2));
            Ok(0)
        }
    }
    let endpoint = unique_endpoint("slow");
    let (_server, requests) = panel(&endpoint);
    let started = Instant::now();
    deliver(
        &endpoint,
        HookEvent::Stop,
        Payload::from_reader(|| Box::new(Never)),
        BUDGET,
    );
    let took = started.elapsed();
    assert!(took >= BUDGET / 2, "{took:?}");
    assert!(took < BUDGET + Duration::from_millis(500), "{took:?}");
    assert!(requests.try_recv().is_err());
}

#[test]
fn a_payload_that_says_nothing_is_not_passed_on() {
    let endpoint = unique_endpoint("nothing");
    let (_server, requests) = panel(&endpoint);
    for payload in ["", "{}", "garbage", r#"{"session_id":7}"#] {
        deliver(
            &endpoint,
            HookEvent::Stop,
            stdin_with(payload.to_owned()),
            AMPLE,
        );
    }
    deliver(
        &endpoint,
        HookEvent::CodexNotify,
        Payload::Given(String::new()),
        AMPLE,
    );
    assert!(requests.recv_timeout(Duration::from_millis(50)).is_err());
}

#[test]
fn a_huge_payload_is_read_only_up_to_the_limit() {
    let endpoint = unique_endpoint("huge");
    let (_server, requests) = panel(&endpoint);
    let payload = claude(&format!(r#","prompt":"{}""#, "x".repeat(4_000_000)));
    // On a busy PC the panel may give up on a hook before it has spoken.
    // Which tries arrive is not what is proven here: what arrives is.
    let until = Instant::now() + PATIENCE;
    let told = loop {
        deliver(
            &endpoint,
            HookEvent::PromptSubmit,
            stdin_with(payload.clone()),
            PATIENCE,
        );
        if let Ok(told) = requests.recv_timeout(AMPLE) {
            break told;
        }
        assert!(Instant::now() < until, "the report never arrived");
    };
    let Request::Session(told) = told else {
        panic!("not a report");
    };
    assert_eq!(told.change, Change::Prompt);
    assert_eq!(
        told.message.map(|message| message.len()),
        Some(limits::HOOK_FIELD_MAX_CHARS)
    );
}
