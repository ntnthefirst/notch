//! Adding to a document and taking it out again, with nobody in between.

use super::*;
use crate::json::{parse, to_compact, to_pretty};

/// The settings of a desktop program that already knows one server.
pub(super) const DESKTOP: &str = r#"{
  "globalShortcut": "Ctrl+Space",
  "mcpServers": {
    "filesystem": {
      "command": "npx",
      "args": ["-y", "@modelcontextprotocol/server-filesystem", "C:\\Users\\someone\\Documents"]
    }
  },
  "preferences": {"menuBarEnabled": true, "zoom": 1.25, "recent": [], "id": 12345678901234567890}
}"#;

/// The settings of a command line tool with permissions and one hook.
pub(super) const TOOL: &str = r#"{
  "permissions": {"allow": ["Bash(cargo test:*)", "Read(src/**)"], "deny": []},
  "env": {"EDITOR": "code", "LIMIT": "20000"},
  "hooks": {
    "PreToolUse": [
      {"matcher": "Bash", "hooks": [{"type": "command", "command": "echo check"}]}
    ]
  },
  "model": "default",
  "unknownFutureSetting": {"nested": [1, 2, {"deep": null}]}
}"#;

pub(super) fn server() -> Value {
    parse(r#"{"command": "C:\\Program Files\\Notch\\notch.exe", "args": ["--mcp"]}"#).unwrap()
}

pub(super) fn hook(event: &str) -> Value {
    let text =
        format!(r#"{{"hooks": [{{"type": "command", "command": "notch.exe --hook {event}"}}]}}"#);
    parse(&text).unwrap()
}

pub(super) fn link_server() -> Vec<Addition> {
    vec![Addition::key(&["mcpServers"], "notch", server())]
}

pub(super) fn link_hooks() -> Vec<Addition> {
    vec![
        Addition::item(&["hooks", "PreToolUse"], hook("tool")),
        Addition::item(&["hooks", "Stop"], hook("stop")),
        Addition::item(&["hooks", "Notification"], hook("notify")),
    ]
}

#[test]
fn a_key_is_added_and_everything_else_stays_in_place() {
    let mut document = parse(DESKTOP).unwrap();
    let record = apply(&mut document, &link_server()).unwrap();

    let expected = concat!(
        r#"{"globalShortcut":"Ctrl+Space","mcpServers":{"filesystem":{"command":"npx","#,
        r#""args":["-y","@modelcontextprotocol/server-filesystem","#,
        r#""C:\\Users\\someone\\Documents"]},"#,
        r#""notch":{"command":"C:\\Program Files\\Notch\\notch.exe","args":["--mcp"]}},"#,
        r#""preferences":{"menuBarEnabled":true,"zoom":1.25,"recent":[],"#,
        r#""id":12345678901234567890}}"#
    );
    assert_eq!(to_compact(&document), expected);
    assert_eq!(record.added(), link_server());
}

#[test]
fn items_are_added_at_the_end_of_their_arrays() {
    let mut document = parse(TOOL).unwrap();
    apply(&mut document, &link_hooks()).unwrap();

    let before_tool = document
        .lookup("hooks.PreToolUse")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(before_tool.len(), 2);
    assert_eq!(
        before_tool[0].lookup("matcher").and_then(Value::as_str),
        Some("Bash")
    );
    assert_eq!(before_tool[1], hook("tool"));
    assert_eq!(document.lookup("hooks.Stop.0"), Some(&hook("stop")));
    assert_eq!(
        document.lookup("hooks.Notification.0"),
        Some(&hook("notify"))
    );

    let top = document.as_object().unwrap().keys().collect::<Vec<_>>();
    assert_eq!(
        top,
        [
            "permissions",
            "env",
            "hooks",
            "model",
            "unknownFutureSetting"
        ]
    );
    let hooks = document.lookup("hooks").and_then(Value::as_object).unwrap();
    assert_eq!(
        hooks.keys().collect::<Vec<_>>(),
        ["PreToolUse", "Stop", "Notification"]
    );
}

#[test]
fn undo_gives_back_the_document_as_it_was() {
    for (text, additions) in [(DESKTOP, link_server()), (TOOL, link_hooks())] {
        let original = parse(text).unwrap();
        let mut document = original.clone();
        let record = apply(&mut document, &additions).unwrap();
        assert_ne!(document, original);

        let report = undo(&mut document, &record);
        assert_eq!(to_pretty(&document), to_pretty(&original));
        assert_eq!(report.removed, record.added().len());
        assert_eq!((report.missing, report.kept.len()), (0, 0));
    }
}

#[test]
fn what_had_to_be_created_on_the_way_is_recorded_and_removed_again() {
    let mut document = parse(r#"{"theme": "dark"}"#).unwrap();
    let record = apply(&mut document, &link_server()).unwrap();
    assert_eq!(
        to_compact(&document),
        concat!(
            r#"{"theme":"dark","mcpServers":{"notch":"#,
            r#"{"command":"C:\\Program Files\\Notch\\notch.exe","args":["--mcp"]}}}"#
        )
    );
    assert_eq!(
        record.added(),
        [
            Addition::key(&[], "mcpServers", Object::new()),
            Addition::key(&["mcpServers"], "notch", server()),
        ]
    );

    let report = undo(&mut document, &record);
    assert_eq!(to_compact(&document), r#"{"theme":"dark"}"#);
    assert_eq!(report.removed, 2);
}

#[test]
fn a_deep_path_is_created_level_by_level() {
    let mut document = parse("{}").unwrap();
    let additions = [Addition::item(&["a", "b", "list"], "x")];
    let record = apply(&mut document, &additions).unwrap();
    assert_eq!(to_compact(&document), r#"{"a":{"b":{"list":["x"]}}}"#);
    assert_eq!(
        record.added(),
        [
            Addition::key(&[], "a", Object::new()),
            Addition::key(&["a"], "b", Object::new()),
            Addition::key(&["a", "b"], "list", Vec::<Value>::new()),
            Addition::item(&["a", "b", "list"], "x"),
        ]
    );
    undo(&mut document, &record);
    assert_eq!(to_compact(&document), "{}");
}

#[test]
fn a_key_can_be_added_at_the_top() {
    let mut document = parse(r#"{"a": 1}"#).unwrap();
    let record = apply(&mut document, &[Addition::key(&[], "b", 2_i64)]).unwrap();
    assert_eq!(to_compact(&document), r#"{"a":1,"b":2}"#);
    undo(&mut document, &record);
    assert_eq!(to_compact(&document), r#"{"a":1}"#);
}

#[test]
fn applying_again_changes_nothing_and_records_nothing() {
    for (text, additions) in [(DESKTOP, link_server()), (TOOL, link_hooks())] {
        let original = parse(text).unwrap();
        let mut document = original.clone();
        let first = apply(&mut document, &additions).unwrap();
        let once = to_pretty(&document);

        for _ in 0..3 {
            let again = apply(&mut document, &additions).unwrap();
            assert!(again.is_empty());
            assert_eq!(to_pretty(&document), once);
        }

        // The first record still undoes all of it.
        undo(&mut document, &first);
        assert_eq!(to_pretty(&document), to_pretty(&original));
    }
}

#[test]
fn the_same_addition_twice_in_one_call_is_added_once() {
    let mut document = parse(r#"{"list": []}"#).unwrap();
    let twice = [
        Addition::item(&["list"], "x"),
        Addition::item(&["list"], "x"),
    ];
    let record = apply(&mut document, &twice).unwrap();
    assert_eq!(to_compact(&document), r#"{"list":["x"]}"#);
    assert_eq!(record.added().len(), 1);
}

#[test]
fn what_was_already_there_is_not_ours_to_remove() {
    // The owner had set up the very same server by hand.
    let mut document = parse(DESKTOP).unwrap();
    let servers = document
        .as_object_mut()
        .and_then(|top| top.get_mut("mcpServers"))
        .and_then(Value::as_object_mut)
        .unwrap();
    servers.insert("notch", server());
    let by_hand = document.clone();

    let record = apply(&mut document, &link_server()).unwrap();
    assert!(record.is_empty());
    let report = undo(&mut document, &record);
    assert_eq!(document, by_hand);
    assert_eq!(report, UndoReport::default());
}

#[test]
fn a_key_that_holds_something_else_is_not_overwritten() {
    let text = r#"{"mcpServers": {"notch": {"command": "another.exe"}}}"#;
    let mut document = parse(text).unwrap();
    let error = apply(&mut document, &link_server()).unwrap_err();
    assert_eq!(
        error,
        PatchError::Occupied {
            path: vec!["mcpServers".to_owned(), "notch".to_owned()]
        }
    );
    assert_eq!(
        error.to_string(),
        "\"mcpServers.notch\" already has another value"
    );
    assert_eq!(document, parse(text).unwrap());
}

#[test]
fn nothing_is_added_when_one_addition_fails() {
    let text = r#"{"hooks": {"Stop": "not a list"}, "keep": true}"#;
    let mut document = parse(text).unwrap();
    let error = apply(&mut document, &link_hooks()).unwrap_err();
    assert_eq!(
        error,
        PatchError::WrongType {
            path: vec!["hooks".to_owned(), "Stop".to_owned()]
        }
    );
    // The first addition would have worked, but is not left half done.
    assert_eq!(to_compact(&document), to_compact(&parse(text).unwrap()));
}

#[test]
fn a_path_through_something_that_is_no_object_is_refused() {
    let cases = [
        (r#"[1, 2]"#, Addition::key(&[], "k", 1_i64), vec![]),
        (r#""text""#, Addition::item(&["list"], 1_i64), vec![]),
        (r#"{"a": 5}"#, Addition::key(&["a"], "k", 1_i64), vec!["a"]),
        (
            r#"{"a": [1]}"#,
            Addition::key(&["a", "b"], "k", 1_i64),
            vec!["a"],
        ),
        (
            r#"{"a": {"b": null}}"#,
            Addition::item(&["a", "b"], 1_i64),
            vec!["a", "b"],
        ),
        (
            r#"{"a": {"b": {}}}"#,
            Addition::item(&["a", "b"], 1_i64),
            vec!["a", "b"],
        ),
        (
            r#"{"a": {"b": []}}"#,
            Addition::key(&["a", "b"], "k", 1_i64),
            vec!["a", "b"],
        ),
    ];
    for (text, addition, path) in cases {
        let mut document = parse(text).unwrap();
        let error = apply(&mut document, &[addition]).unwrap_err();
        let path = path.into_iter().map(str::to_owned).collect();
        assert_eq!(error, PatchError::WrongType { path }, "{text}");
        assert_eq!(document, parse(text).unwrap(), "{text}");
    }
}

#[test]
fn a_refusal_reads_as_a_sentence() {
    let error = PatchError::WrongType {
        path: vec!["hooks".to_owned(), "Stop".to_owned()],
    };
    assert_eq!(
        error.to_string(),
        "\"hooks.Stop\" holds something else than expected"
    );
}

#[test]
fn undoing_twice_removes_nothing_more() {
    let original = parse(TOOL).unwrap();
    let mut document = original.clone();
    let record = apply(&mut document, &link_hooks()).unwrap();
    undo(&mut document, &record);

    let report = undo(&mut document, &record);
    assert_eq!(document, original);
    assert_eq!(report.removed, 0);
    assert_eq!(report.missing, record.added().len());
    assert!(report.kept.is_empty());
}

#[test]
fn link_unlink_and_link_again_ends_where_it_began() {
    let original = parse(DESKTOP).unwrap();
    let mut document = original.clone();
    for _ in 0..3 {
        let record = apply(&mut document, &link_server()).unwrap();
        assert_eq!(record.added().len(), 1);
        undo(&mut document, &record);
        assert_eq!(to_pretty(&document), to_pretty(&original));
    }
}
