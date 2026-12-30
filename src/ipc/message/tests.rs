use super::*;
use crate::ai::Tool;
use crate::ai::hub::{Change, Event, EventKind, NoAnswer};
use crate::json;
use crate::shelf::targets::Target;
use crate::theme::ai as limits;

fn client() -> Client {
    Client {
        id: "mcp-4242-1".to_owned(),
        tool: Some(Tool::ClaudeCode),
        cwd: r"C:\code\notch".to_owned(),
    }
}

fn nameless() -> Client {
    Client {
        id: "mcp-7-2".to_owned(),
        tool: None,
        cwd: String::new(),
    }
}

fn requests() -> Vec<Request> {
    let widget = json::parse(r#"{"type":"stat","label":"Tests","value":"412"}"#).unwrap();
    let mut all = vec![
        Request::Notify {
            client: client(),
            title: "Build klaar".to_owned(),
            body: "Alles groen, caf\u{e9} \"quoted\"\nline".to_owned(),
        },
        Request::Status {
            client: nameless(),
            state: State::Waiting,
            text: String::new(),
        },
        Request::Ask {
            client: client(),
            question: "Welke?".to_owned(),
            options: vec!["Een".to_owned(), "Twee".to_owned()],
            timeout_ms: 120_000,
        },
        Request::Outcome {
            client: client(),
            question: 7,
        },
        Request::Withdraw {
            client: client(),
            question: u64::MAX,
        },
        Request::SetWidget {
            client: client(),
            id: "tests".to_owned(),
            widget,
        },
        Request::RemoveWidget {
            client: client(),
            id: "tests".to_owned(),
        },
        Request::ListWidgets { client: client() },
        Request::ReadEvents {
            client: client(),
            max: 20,
        },
        Request::Bye { client: nameless() },
    ];
    let changes = [
        Change::Opened,
        Change::Prompt,
        Change::State(State::Working),
        Change::State(State::Waiting),
        Change::State(State::Done),
        Change::Idle,
        Change::Ended,
    ];
    for (number, change) in changes.into_iter().enumerate() {
        all.push(Request::Session(SessionReport {
            tool: (number % 2 == 0).then_some(Tool::Codex),
            session: format!("0c5f-{number}"),
            cwd: r"C:\code\notch".to_owned(),
            change,
            message: (number % 3 == 0).then(|| "laatste bericht".to_owned()),
        }));
    }
    all.extend(file_requests());
    all
}

/// Files for every action, with what a path can hold, and none at all.
fn file_requests() -> Vec<Request> {
    let mut all: Vec<Request> = Target::ALL
        .into_iter()
        .map(|action| Request::Files {
            action,
            files: vec![
                "C:\\Users\\Ada\\Mijn documenten\\caf\u{e9} \"plan\" (1).pdf".to_owned(),
                r"\\nas\foto's\zomer\".to_owned(),
            ],
        })
        .collect();
    all.push(Request::Files {
        action: Target::Keep,
        files: Vec::new(),
    });
    all
}

fn responses() -> Vec<Response> {
    let event = |seq, kind| Event {
        seq,
        age_ms: seq * 10,
        kind,
    };
    let mut all = vec![
        Response::Done,
        Response::Shown { notice: 3 },
        Response::Asked { question: 12 },
        Response::Outcome(Outcome::Pending),
        Response::Outcome(Outcome::Answered {
            index: 1,
            option: "Nee".to_owned(),
        }),
        Response::Widgets(vec![]),
        Response::Widgets(vec!["weather".to_owned(), "ci".to_owned()]),
        Response::Events(Batch::default()),
        Response::Events(Batch {
            missed: 4,
            events: vec![
                event(
                    1,
                    EventKind::Answered {
                        question: 12,
                        index: 0,
                        option: "Ja".to_owned(),
                    },
                ),
                event(
                    2,
                    EventKind::Unanswered {
                        question: 13,
                        reason: NoAnswer::Dismissed,
                    },
                ),
                event(
                    3,
                    EventKind::Action {
                        widget: "ci".to_owned(),
                        action: "rerun".to_owned(),
                    },
                ),
                event(4, EventKind::Dismissed { notice: 3 }),
            ],
        }),
        Response::Taken { files: 0 },
        Response::Taken { files: 2_000 },
        Response::Refused("No such widget.".to_owned()),
    ];
    for reason in NoAnswer::ALL {
        all.push(Response::Outcome(Outcome::NoAnswer(reason)));
    }
    all
}

#[test]
fn every_request_comes_back_as_it_was_sent() {
    for request in requests() {
        let bytes = request.to_bytes();
        assert!(bytes.len() <= limits::FRAME_MAX_BYTES);
        assert_eq!(Request::from_bytes(&bytes), Some(request));
    }
}

#[test]
fn every_response_comes_back_as_it_was_sent() {
    for response in responses() {
        assert_eq!(
            Response::from_bytes(&response.to_bytes()),
            Some(response.clone())
        );
    }
}

#[test]
fn only_a_session_report_goes_without_an_answer() {
    for request in requests() {
        let is_report = matches!(request, Request::Session(_));
        assert_eq!(request.wants_answer(), !is_report);
    }
}

#[test]
fn a_message_is_one_line_of_json_with_its_version() {
    let bytes = Request::Bye { client: client() }.to_bytes();
    let text = String::from_utf8(bytes).unwrap();
    assert!(!text.contains('\n'));
    assert!(text.starts_with(r#"{"v":1,"kind":"bye","#), "{text}");
}

#[test]
fn a_request_is_not_a_response_and_the_other_way_round() {
    for request in requests() {
        assert_eq!(Response::from_bytes(&request.to_bytes()), None);
    }
    for response in responses() {
        assert_eq!(Request::from_bytes(&response.to_bytes()), None);
    }
}

#[test]
fn messages_of_another_version_are_turned_down() {
    for version in ["0", "2", "\"1\"", "1.5", "-1", "null"] {
        let text = format!(r#"{{"v":{version},"kind":"done"}}"#);
        assert_eq!(Response::from_bytes(text.as_bytes()), None, "{text}");
    }
    assert_eq!(Response::from_bytes(br#"{"kind":"done"}"#), None);
}

#[test]
fn what_is_not_a_message_gives_nothing_and_never_panics() {
    let nested = format!("{}1{}", "[".repeat(5_000), "]".repeat(5_000));
    let cases: Vec<Vec<u8>> = vec![
        Vec::new(),
        b" ".to_vec(),
        b"null".to_vec(),
        b"[]".to_vec(),
        b"\"session\"".to_vec(),
        b"{".to_vec(),
        b"{}".to_vec(),
        br#"{"v":1}"#.to_vec(),
        br#"{"v":1,"kind":7}"#.to_vec(),
        br#"{"v":1,"kind":"shutdown"}"#.to_vec(),
        br#"{"v":1,"kind":"read_clipboard","client":{"id":"x","cwd":""}}"#.to_vec(),
        br#"{"v":1,"kind":"bye"}"#.to_vec(),
        br#"{"v":1,"kind":"bye","client":"x"}"#.to_vec(),
        br#"{"v":1,"kind":"bye","client":{"id":7,"cwd":""}}"#.to_vec(),
        br#"{"v":1,"kind":"bye","client":{"id":"x"}}"#.to_vec(),
        br#"{"v":1,"kind":"bye","client":{"id":"x","cwd":"","tool":"other"}}"#.to_vec(),
        br#"{"v":1,"kind":"bye","client":{"id":"x","cwd":"","tool":7}}"#.to_vec(),
        br#"{"v":1,"kind":"kind","v":1}"#.to_vec(),
        vec![0xff, 0xfe, 0x00],
        nested.into_bytes(),
        vec![b'{'; limits::FRAME_MAX_BYTES + 1],
    ];
    for case in cases {
        assert_eq!(Request::from_bytes(&case), None);
        assert_eq!(Response::from_bytes(&case), None);
    }
}

#[test]
fn a_request_with_a_field_of_the_wrong_kind_is_turned_down() {
    let ok = r#"{"v":1,"kind":"ask","client":{"id":"x","cwd":""},"question":"Q?","options":["a","b"],"timeout_ms":1000}"#;
    assert!(Request::from_bytes(ok.as_bytes()).is_some());
    let broken = [
        ok.replace(r#""question":"Q?""#, r#""question":["Q?"]"#),
        ok.replace(r#""options":["a","b"]"#, r#""options":"a,b""#),
        ok.replace(r#""options":["a","b"]"#, r#""options":["a",2]"#),
        ok.replace(r#""options":["a","b"]"#, r#""options":["a",["b"]]"#),
        ok.replace(r#""timeout_ms":1000"#, r#""timeout_ms":-5"#),
        ok.replace(r#""timeout_ms":1000"#, r#""timeout_ms":1.5"#),
        ok.replace(r#""timeout_ms":1000"#, r#""timeout_ms":"1000""#),
        ok.replace(r#","timeout_ms":1000"#, ""),
    ];
    for text in broken {
        assert_eq!(Request::from_bytes(text.as_bytes()), None, "{text}");
    }
}

#[test]
fn a_session_report_with_an_unknown_change_or_tool_is_turned_down() {
    let ok = r#"{"v":1,"kind":"session","tool":"codex","session":"s","cwd":"","change":"done"}"#;
    assert!(Request::from_bytes(ok.as_bytes()).is_some());
    for (from, to) in [
        (r#""change":"done""#, r#""change":"paused""#),
        (r#""change":"done""#, r#""change":true"#),
        (r#""tool":"codex""#, r#""tool":"cursor""#),
        (r#""session":"s""#, r#""session":null"#),
        (r#""cwd":"""#, r#""cwd":"","message":7"#),
    ] {
        let text = ok.replace(from, to);
        assert_ne!(text, ok);
        assert_eq!(Request::from_bytes(text.as_bytes()), None, "{text}");
    }
}

#[test]
fn files_with_an_unknown_action_or_a_path_that_is_no_text_are_turned_down() {
    let ok = r#"{"v":1,"kind":"files","action":"convert","files":["C:\\a.png"]}"#;
    assert_eq!(
        Request::from_bytes(ok.as_bytes()),
        Some(Request::Files {
            action: Target::Convert,
            files: vec![r"C:\a.png".to_owned()],
        })
    );
    for (from, to) in [
        (r#""action":"convert""#, r#""action":"delete""#),
        (r#""action":"convert""#, r#""action":1"#),
        (r#""action":"convert","#, ""),
        (r#"["C:\\a.png"]"#, r#""C:\\a.png""#),
        (r#"["C:\\a.png"]"#, r#"["C:\\a.png",7]"#),
        (r#","files":["C:\\a.png"]"#, ""),
    ] {
        let text = ok.replace(from, to);
        assert_ne!(text, ok);
        assert_eq!(Request::from_bytes(text.as_bytes()), None, "{text}");
    }
}

#[test]
fn a_widget_must_be_an_object() {
    let ok = r#"{"v":1,"kind":"set_widget","client":{"id":"x","cwd":""},"id":"w","widget":{}}"#;
    assert!(Request::from_bytes(ok.as_bytes()).is_some());
    for other in ["[]", "\"text\"", "7", "null", "true"] {
        let text = ok.replace(r#""widget":{}"#, &format!(r#""widget":{other}"#));
        assert_eq!(Request::from_bytes(text.as_bytes()), None, "{text}");
    }
}

#[test]
fn a_read_cannot_ask_for_more_than_fits_a_number() {
    let text = r#"{"v":1,"kind":"read_events","client":{"id":"x","cwd":""},"max":4294967296}"#;
    assert_eq!(Request::from_bytes(text.as_bytes()), None);
}

#[test]
fn keys_the_reader_does_not_know_are_ignored() {
    let text = r#"{"v":1,"kind":"done","later":{"anything":[1,2,3]}}"#;
    assert_eq!(Response::from_bytes(text.as_bytes()), Some(Response::Done));
}
