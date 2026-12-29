//! Undo after the owner of the document has edited it, and keeping the
//! record between runs.

use super::tests::{DESKTOP, TOOL, hook, link_hooks, link_server};
use super::*;
use crate::json::{parse, to_compact, to_pretty};

/// The value at `path`, to edit it the way the owner of the file would.
fn at<'a>(document: &'a mut Value, path: &[&str]) -> &'a mut Value {
    path.iter().fold(document, |value, part| {
        value.as_object_mut().unwrap().get_mut(part).unwrap()
    })
}

fn object_at<'a>(document: &'a mut Value, path: &[&str]) -> &'a mut Object {
    at(document, path).as_object_mut().unwrap()
}

fn array_at<'a>(document: &'a mut Value, path: &[&str]) -> &'a mut Vec<Value> {
    at(document, path).as_array_mut().unwrap()
}

fn other_server() -> Value {
    parse(r#"{"command": "uvx", "args": ["mcp-server-git"]}"#).unwrap()
}

#[test]
fn an_entry_the_owner_added_next_to_ours_stays() {
    let mut document = parse(DESKTOP).unwrap();
    let record = apply(&mut document, &link_server()).unwrap();
    object_at(&mut document, &["mcpServers"]).insert("git", other_server());

    let report = undo(&mut document, &record);
    let servers = object_at(&mut document, &["mcpServers"]);
    assert_eq!(servers.keys().collect::<Vec<_>>(), ["filesystem", "git"]);
    assert_eq!(
        (report.removed, report.missing, report.kept.len()),
        (1, 0, 0)
    );
}

#[test]
fn an_object_we_created_stays_once_the_owner_uses_it() {
    let mut document = parse(r#"{"theme": "dark"}"#).unwrap();
    let record = apply(&mut document, &link_server()).unwrap();
    object_at(&mut document, &["mcpServers"]).insert("git", other_server());

    let report = undo(&mut document, &record);
    assert_eq!(
        to_compact(&document),
        r#"{"theme":"dark","mcpServers":{"git":{"command":"uvx","args":["mcp-server-git"]}}}"#
    );
    assert_eq!(report.removed, 1);
    assert_eq!(
        report.kept,
        [Addition::key(&[], "mcpServers", Object::new())]
    );
}

#[test]
fn an_entry_the_owner_changed_is_left_alone() {
    let mut document = parse(DESKTOP).unwrap();
    let record = apply(&mut document, &link_server()).unwrap();
    array_at(&mut document, &["mcpServers", "notch", "args"]).push(Value::from("--verbose"));
    let edited = document.clone();

    let report = undo(&mut document, &record);
    assert_eq!(document, edited);
    assert_eq!(report.removed, 0);
    assert_eq!(report.kept, link_server());
}

#[test]
fn an_entry_the_owner_removed_is_simply_gone() {
    let original = parse(DESKTOP).unwrap();
    let mut document = original.clone();
    let record = apply(&mut document, &link_server()).unwrap();
    object_at(&mut document, &["mcpServers"]).remove("notch");

    let report = undo(&mut document, &record);
    assert_eq!(document, original);
    assert_eq!(
        (report.removed, report.missing, report.kept.len()),
        (0, 1, 0)
    );
}

#[test]
fn an_entry_whose_keys_were_reordered_is_still_what_we_wrote() {
    let original = parse(DESKTOP).unwrap();
    let mut document = original.clone();
    let record = apply(&mut document, &link_server()).unwrap();
    // Some tools sort the keys of a file when they save it.
    let sorted = parse(r#"{"args": ["--mcp"], "command": "C:\\Program Files\\Notch\\notch.exe"}"#);
    object_at(&mut document, &["mcpServers"]).insert("notch", sorted.unwrap());

    let report = undo(&mut document, &record);
    assert_eq!(to_pretty(&document), to_pretty(&original));
    assert_eq!(report.removed, 1);
}

#[test]
fn a_parent_the_owner_removed_or_replaced_ends_the_matter() {
    let mut document = parse(DESKTOP).unwrap();
    let record = apply(&mut document, &link_server()).unwrap();
    document.as_object_mut().unwrap().remove("mcpServers");
    let report = undo(&mut document, &record);
    assert_eq!((report.removed, report.missing), (0, 1));
    assert!(document.get("mcpServers").is_none());

    let mut document = parse(TOOL).unwrap();
    let record = apply(&mut document, &link_hooks()).unwrap();
    document
        .as_object_mut()
        .unwrap()
        .insert("hooks", "disabled");
    let edited = document.clone();
    let report = undo(&mut document, &record);
    assert_eq!(document, edited);
    assert_eq!((report.removed, report.missing), (0, record.added().len()));
}

#[test]
fn our_item_is_found_among_the_owners_items_wherever_it_moved() {
    let mut document = parse(TOOL).unwrap();
    let record = apply(&mut document, &link_hooks()).unwrap();
    let theirs = parse(r#"{"hooks": [{"type": "command", "command": "say done"}]}"#).unwrap();
    let stop = array_at(&mut document, &["hooks", "Stop"]);
    stop.insert(0, theirs.clone());
    stop.push(theirs.clone());
    stop.swap(1, 2);
    array_at(&mut document, &["hooks", "PreToolUse"]).reverse();

    let report = undo(&mut document, &record);
    assert_eq!(
        array_at(&mut document, &["hooks", "Stop"]),
        &[theirs.clone(), theirs]
    );
    let before_tool = array_at(&mut document, &["hooks", "PreToolUse"]);
    assert_eq!(before_tool.len(), 1);
    assert_eq!(
        before_tool[0].get("matcher").and_then(Value::as_str),
        Some("Bash")
    );
    assert!(document.lookup("hooks.Notification").is_none());
    // Three items and the emptied Notification list went; the Stop list we
    // created now holds the owner's hooks and stays.
    assert_eq!(report.removed, 4);
    assert_eq!(
        report.kept,
        [Addition::key(&["hooks"], "Stop", Vec::<Value>::new())]
    );
}

#[test]
fn an_item_the_owner_changed_is_left_alone() {
    let mut document = parse(TOOL).unwrap();
    let record = apply(&mut document, &link_hooks()).unwrap();
    let changed = hook("stop --quiet");
    array_at(&mut document, &["hooks", "Stop"])[0] = changed.clone();

    let report = undo(&mut document, &record);
    assert_eq!(document.lookup("hooks.Stop.0"), Some(&changed));
    assert_eq!(array_at(&mut document, &["hooks", "PreToolUse"]).len(), 1);
    assert_eq!(report.missing, 1);
    assert_eq!(report.kept.len(), 1);
}

#[test]
fn of_two_equal_items_only_ours_is_removed() {
    let mut document = parse(r#"{"list": ["a"]}"#).unwrap();
    let record = apply(&mut document, &[Addition::item(&["list"], "x")]).unwrap();
    // The owner adds the same item once more, and one of their own.
    array_at(&mut document, &["list"]).extend([Value::from("x"), Value::from("b")]);

    undo(&mut document, &record);
    assert_eq!(to_compact(&document), r#"{"list":["a","x","b"]}"#);
}

#[test]
fn an_equal_item_that_was_there_before_is_not_removed() {
    let text = r#"{"list": ["a", "x"]}"#;
    let mut document = parse(text).unwrap();
    let record = apply(&mut document, &[Addition::item(&["list"], "x")]).unwrap();
    assert!(record.is_empty());
    undo(&mut document, &record);
    assert_eq!(document, parse(text).unwrap());
}

#[test]
fn the_record_has_a_plain_form() {
    let mut document = parse(r#"{"hooks": {}}"#).unwrap();
    let additions = [
        Addition::key(&["servers"], "notch", true),
        Addition::item(&["hooks", "Stop"], "run"),
    ];
    let record = apply(&mut document, &additions).unwrap();
    assert_eq!(
        to_compact(&record.to_json()),
        concat!(
            r#"{"added":[{"path":[],"key":"servers","value":{}},"#,
            r#"{"path":["servers"],"key":"notch","value":true},"#,
            r#"{"path":["hooks"],"key":"Stop","value":[]},"#,
            r#"{"path":["hooks","Stop"],"item":"run"}]}"#
        )
    );
}

#[test]
fn a_record_that_was_stored_still_undoes_everything() {
    for (text, additions) in [(DESKTOP, link_server()), (TOOL, link_hooks())] {
        let original = parse(text).unwrap();
        let mut document = original.clone();
        let record = apply(&mut document, &additions).unwrap();

        let stored = to_pretty(&record.to_json());
        let restored = Undo::from_json(&parse(&stored).unwrap()).unwrap();
        assert_eq!(restored, record);

        // The document went to disk and back as well.
        let mut document = parse(&to_pretty(&document)).unwrap();
        undo(&mut document, &restored);
        assert_eq!(to_pretty(&document), to_pretty(&original));
    }
}

#[test]
fn an_empty_record_is_a_record_too() {
    let empty = Undo::default();
    assert_eq!(to_compact(&empty.to_json()), r#"{"added":[]}"#);
    assert_eq!(Undo::from_json(&empty.to_json()), Some(empty));
}

#[test]
fn anything_that_is_not_exactly_a_record_is_refused() {
    for text in [
        "null",
        "[]",
        "{}",
        r#"{"added": {}}"#,
        r#"{"added": [], "extra": 1}"#,
        r#"{"added": [5]}"#,
        r#"{"added": [{}]}"#,
        r#"{"added": [{"path": [], "key": "k"}]}"#,
        r#"{"added": [{"path": [], "value": 1}]}"#,
        r#"{"added": [{"key": "k", "value": 1}]}"#,
        r#"{"added": [{"path": "a", "key": "k", "value": 1}]}"#,
        r#"{"added": [{"path": [1], "key": "k", "value": 1}]}"#,
        r#"{"added": [{"path": [], "key": 7, "value": 1}]}"#,
        r#"{"added": [{"path": [], "key": "k", "value": 1, "item": 1}]}"#,
        r#"{"added": [{"path": [], "item": 1, "more": 1}]}"#,
        r#"{"added": [{"path": [], "item": 1}, "junk"]}"#,
    ] {
        assert_eq!(Undo::from_json(&parse(text).unwrap()), None, "{text}");
    }
}

#[test]
fn records_of_later_additions_merge_into_one() {
    let original = parse(TOOL).unwrap();
    let mut document = original.clone();
    let mut record = apply(&mut document, &link_server()).unwrap();
    let later = apply(&mut document, &link_hooks()).unwrap();
    record.merge(later);
    // Linking again finds everything in place and adds nothing to merge.
    record.merge(apply(&mut document, &link_hooks()).unwrap());
    assert_eq!(record.added().len(), 7);

    let report = undo(&mut document, &record);
    assert_eq!(to_pretty(&document), to_pretty(&original));
    assert_eq!(report.removed, 7);
}
