use super::*;
use crate::ai::Tool as AiTool;
use crate::json;

fn client() -> Client {
    Client {
        id: "mcp-1".to_owned(),
        tool: Some(AiTool::ClaudeCode),
        cwd: r"C:\code\notch".to_owned(),
    }
}

fn arguments(text: &str) -> Object {
    match json::parse(text).unwrap() {
        Value::Object(object) => object,
        other => panic!("not an object: {other:?}"),
    }
}

fn call(name: &str, text: &str) -> Result<Request, CallError> {
    request(name, &arguments(text), &client())
}

/// The whole surface an AI tool gets: every tool with every argument.
///
/// Changing this list changes what AI tools can do on the user's PC. A new
/// entry must never reach the clipboard, notes, the calendar, Windows
/// notifications, files or keystrokes.
const SURFACE: &[(&str, &[&str])] = &[
    ("notify", &["title", "body"]),
    ("set_status", &["state", "text"]),
    ("ask_user", &["question", "options", "timeout_seconds"]),
    ("set_widget", &["id", "widget"]),
    ("remove_widget", &["id"]),
    ("list_widgets", &[]),
    ("read_events", &["max"]),
];

#[test]
fn the_tool_list_is_exactly_the_pinned_surface() {
    let actual: Vec<(&str, Vec<&str>)> = TOOLS
        .iter()
        .map(|tool| (tool.name, tool.fields.iter().map(|f| f.name).collect()))
        .collect();
    let pinned: Vec<(&str, Vec<&str>)> = SURFACE
        .iter()
        .map(|(name, fields)| (*name, fields.to_vec()))
        .collect();
    assert_eq!(actual, pinned);
}

#[test]
fn what_the_client_is_told_is_the_same_surface() {
    let listed = list();
    let tools = listed.get("tools").and_then(Value::as_array).unwrap();
    assert_eq!(tools.len(), SURFACE.len());
    for (tool, (name, fields)) in tools.iter().zip(SURFACE) {
        assert_eq!(tool.get("name").and_then(Value::as_str), Some(*name));
        assert!(
            !tool
                .get("description")
                .and_then(Value::as_str)
                .unwrap()
                .is_empty()
        );
        let schema = tool.get("inputSchema").unwrap();
        assert_eq!(schema.get("type").and_then(Value::as_str), Some("object"));
        assert_eq!(
            schema.get("additionalProperties"),
            Some(&Value::Bool(false))
        );
        let properties = schema.get("properties").and_then(Value::as_object).unwrap();
        assert_eq!(properties.keys().collect::<Vec<_>>(), fields.to_vec());
    }
}

#[test]
fn no_tool_and_no_argument_is_named_after_what_tools_may_not_touch() {
    let forbidden = [
        "clip",
        "paste",
        "note",
        "calendar",
        "agenda",
        "event_log",
        "file",
        "path",
        "dir",
        "folder",
        "key",
        "type_text",
        "input",
        "shell",
        "command",
        "exec",
        "run",
        "url",
        "open",
        "screen",
        "window",
    ];
    for tool in &TOOLS {
        let names = std::iter::once(tool.name).chain(tool.fields.iter().map(|f| f.name));
        for name in names {
            for word in forbidden {
                // `notify` shows a notice of the tool's own; it reads nothing.
                assert!(!name.contains(word), "{} has \"{name}\"", tool.name);
            }
        }
    }
}

#[test]
fn every_tool_refuses_an_argument_it_does_not_declare() {
    let valid = [
        ("notify", r#"{"title":"Hi"}"#),
        ("set_status", r#"{"state":"working"}"#),
        ("ask_user", r#"{"question":"Q?","options":["a","b"]}"#),
        ("set_widget", r#"{"id":"w","widget":{}}"#),
        ("remove_widget", r#"{"id":"w"}"#),
        ("list_widgets", "{}"),
        ("read_events", "{}"),
    ];
    assert_eq!(valid.len(), TOOLS.len());
    for (name, text) in valid {
        assert!(call(name, text).is_ok(), "{name}");
        for extra in [
            "path",
            "file",
            "clipboard",
            "keys",
            "notes",
            "calendar",
            "target",
        ] {
            let mut given = arguments(text);
            given.insert(extra, "x");
            let refused = request(name, &given, &client());
            assert!(
                matches!(refused, Err(CallError::BadArguments(_))),
                "{name} took \"{extra}\""
            );
        }
    }
}

#[test]
fn a_tool_that_is_not_in_the_list_does_not_exist() {
    for name in [
        "read_clipboard",
        "get_notes",
        "list_calendar",
        "read_notifications",
        "read_file",
        "send_keys",
        "Notify",
        "notify ",
        "",
    ] {
        assert_eq!(call(name, "{}"), Err(CallError::UnknownTool), "{name}");
    }
}

#[test]
fn a_notice_and_a_status_carry_their_texts() {
    assert_eq!(
        call("notify", r#"{"title":"Build klaar","body":"412 tests"}"#),
        Ok(Request::Notify {
            client: client(),
            title: "Build klaar".to_owned(),
            body: "412 tests".to_owned(),
        })
    );
    assert_eq!(
        call("set_status", r#"{"state":"waiting"}"#),
        Ok(Request::Status {
            client: client(),
            state: State::Waiting,
            text: String::new(),
        })
    );
    assert!(call("set_status", r#"{"state":"paused"}"#).is_err());
}

#[test]
fn a_question_waits_two_minutes_unless_told_otherwise() {
    let asked = call(
        "ask_user",
        r#"{"question":"Welke?","options":["Een","Twee"]}"#,
    );
    assert_eq!(
        asked,
        Ok(Request::Ask {
            client: client(),
            question: "Welke?".to_owned(),
            options: vec!["Een".to_owned(), "Twee".to_owned()],
            timeout_ms: limits::QUESTION_TIMEOUT_DEFAULT_MS,
        })
    );
    let Ok(Request::Ask { timeout_ms, .. }) = call(
        "ask_user",
        r#"{"question":"Welke?","options":["Een","Twee"],"timeout_seconds":45}"#,
    ) else {
        panic!("not asked");
    };
    assert_eq!(timeout_ms, 45_000);
}

#[test]
fn a_question_cannot_carry_a_default_or_a_preferred_answer() {
    for extra in [
        "default",
        "default_option",
        "recommended",
        "preselected",
        "highlight",
    ] {
        let text = format!(r#"{{"question":"Q?","options":["a","b"],"{extra}":0}}"#);
        assert!(call("ask_user", &text).is_err(), "{extra}");
    }
}

#[test]
fn a_question_outside_the_limits_is_refused_before_it_is_sent() {
    for text in [
        r#"{"question":"Q?","options":["only"]}"#,
        r#"{"question":"Q?","options":["1","2","3","4","5","6","7"]}"#,
        r#"{"question":"","options":["a","b"]}"#,
        r#"{"question":"Q?","options":["a","b"],"timeout_seconds":5}"#,
        r#"{"question":"Q?","options":["a","b"],"timeout_seconds":901}"#,
        r#"{"question":"Q?","options":["a","b"],"timeout_seconds":0.5}"#,
        r#"{"options":["a","b"]}"#,
        r#"{"question":"Q?"}"#,
    ] {
        assert!(
            matches!(call("ask_user", text), Err(CallError::BadArguments(_))),
            "{text}"
        );
    }
    let long = format!(
        r#"{{"question":"{}","options":["a","b"]}}"#,
        "q".repeat(limits::QUESTION_MAX_CHARS + 1)
    );
    assert!(call("ask_user", &long).is_err());
}

#[test]
fn a_widget_travels_as_the_data_it_was_given() {
    let asked = call(
        "set_widget",
        r#"{"id":"ci","widget":{"type":"stat","value":"3"}}"#,
    );
    let Ok(Request::SetWidget { id, widget, .. }) = asked else {
        panic!("not set");
    };
    assert_eq!(id, "ci");
    assert_eq!(json::to_compact(&widget), r#"{"type":"stat","value":"3"}"#);
    assert!(call("set_widget", r#"{"id":"../ci","widget":{}}"#).is_err());
    assert!(call("set_widget", r#"{"id":"ci","widget":"<script>"}"#).is_err());
    assert!(call("set_widget", r#"{"id":"ci"}"#).is_err());
}

#[test]
fn events_are_read_twenty_at_a_time_unless_told_otherwise() {
    assert_eq!(
        call("read_events", "{}"),
        Ok(Request::ReadEvents {
            client: client(),
            max: limits::EVENTS_PER_READ_DEFAULT,
        })
    );
    assert_eq!(
        call("read_events", r#"{"max":50}"#),
        Ok(Request::ReadEvents {
            client: client(),
            max: 50,
        })
    );
    assert!(call("read_events", r#"{"max":51}"#).is_err());
    assert!(call("read_events", r#"{"max":0}"#).is_err());
}

#[test]
fn no_tool_knows_of_mail() {
    let all = json::to_compact(&list()).to_lowercase();
    for word in ["mail", "inbox", "message", "sender"] {
        assert!(!all.contains(word), "a tool speaks of {word}");
    }
    for name in ["read_mail", "mail", "list_messages", "send_mail"] {
        assert!(call(name, "{}").is_err());
    }
}
