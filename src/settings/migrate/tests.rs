//! The format has had one version so far, so the chain of steps is still
//! empty. These tests run the same machinery over a chain of their own: an
//! imagined history of three versions.

use super::*;
use crate::json::{parse, to_compact};
use crate::settings::general::{Language, Mode};
use crate::settings::{CURRENT_VERSION, Document};

/// Version 1 kept one switch at the top of the file. Version 2 has a mode
/// in the general section.
fn auto_hide_into_general(file: &mut Object) {
    let Some(old) = file.remove("autohide") else {
        return;
    };
    let mode = if old.as_bool() == Some(false) {
        "always_visible"
    } else {
        "auto_hide"
    };
    let (general, _) = file.get_or_insert_with("general", || Value::Object(Object::new()));
    if let Some(general) = general.as_object_mut() {
        general.insert("mode", mode);
    }
}

/// Version 2 kept the shortcut as `general.hotkey`. Version 3 has a section
/// for shortcuts.
fn hotkey_into_shortcuts(file: &mut Object) {
    let general = file.get_mut("general").and_then(Value::as_object_mut);
    let Some(hotkey) = general.and_then(|general| general.remove("hotkey")) else {
        return;
    };
    let (shortcuts, _) = file.get_or_insert_with("shortcuts", || Value::Object(Object::new()));
    if let Some(shortcuts) = shortcuts.as_object_mut() {
        shortcuts.insert("toggle", hotkey);
    }
}

const CHAIN: &[Step] = &[auto_hide_into_general, hotkey_into_shortcuts];

fn object(text: &str) -> Object {
    parse(text).unwrap().as_object().unwrap().clone()
}

/// The file `text` after running the imagined chain over it.
fn migrated(text: &str) -> String {
    let mut file = object(text);
    run(&mut file, CHAIN);
    to_compact(&Value::Object(file))
}

#[test]
fn the_oldest_file_runs_through_every_step() {
    let old = r#"{"version": 1, "autohide": false,
                  "general": {"hotkey": "Ctrl+Alt+H", "language": "nl"}, "theme": "custom"}"#;
    assert_eq!(
        migrated(old),
        concat!(
            r#"{"version":3,"general":{"language":"nl","mode":"always_visible"},"#,
            r#""theme":"custom","shortcuts":{"toggle":"Ctrl+Alt+H"}}"#
        )
    );
}

#[test]
fn a_file_starts_at_the_step_after_its_own_version() {
    // The first step must not run: a top-level "autohide" in a version 2
    // file is not the old switch, so it stays.
    let old = r#"{"version": 2, "autohide": true, "general": {"hotkey": "Ctrl+Alt+H"}}"#;
    assert_eq!(
        migrated(old),
        r#"{"version":3,"autohide":true,"general":{},"shortcuts":{"toggle":"Ctrl+Alt+H"}}"#
    );
}

#[test]
fn an_up_to_date_file_is_not_changed() {
    let current = r#"{"version":3,"autohide":true,"general":{"hotkey":"x"},"more":[1,2]}"#;
    assert_eq!(migrated(current), current);
}

#[test]
fn a_file_from_a_newer_build_is_left_alone_version_included() {
    for newer in [
        r#"{"version":4,"autohide":false,"general":{"hotkey":"x"}}"#,
        r#"{"autohide":false,"version":4000000000}"#,
        r#"{"version":18446744073709551615}"#,
    ] {
        assert_eq!(migrated(newer), newer);
    }
}

#[test]
fn a_file_without_a_usable_version_counts_as_the_first() {
    assert_eq!(
        migrated(r#"{"autohide": false}"#),
        r#"{"general":{"mode":"always_visible"},"version":3}"#
    );
    for version in ["\"2\"", "0", "-1", "2.5", "null", "[3]", "true"] {
        let old = format!(r#"{{"version": {version}, "autohide": true}}"#);
        let expected = r#"{"version":3,"general":{"mode":"auto_hide"}}"#;
        assert_eq!(migrated(&old), expected, "{version}");
    }
}

#[test]
fn a_whole_number_written_as_a_float_is_still_a_version() {
    assert_eq!(
        migrated(r#"{"version": 3.0, "autohide": true}"#),
        r#"{"version":3,"autohide":true}"#
    );
    assert_eq!(
        migrated(r#"{"version": 2.0, "autohide": true}"#),
        r#"{"version":3,"autohide":true}"#
    );
}

#[test]
fn steps_cope_with_files_that_lack_what_they_move() {
    assert_eq!(migrated("{}"), r#"{"version":3}"#);
    assert_eq!(
        migrated(r#"{"general": "broken"}"#),
        r#"{"general":"broken","version":3}"#
    );
    assert_eq!(
        migrated(r#"{"autohide": true, "general": 7}"#),
        r#"{"general":7,"version":3}"#
    );
}

#[test]
fn migrating_twice_is_the_same_as_once() {
    let old = r#"{"version": 1, "autohide": false, "general": {"hotkey": "Ctrl+Alt+H"}}"#;
    let once = migrated(old);
    assert_eq!(migrated(&once), once);
}

#[test]
fn an_old_file_becomes_settings_and_keeps_what_nobody_knows() {
    let old = object(
        r#"{"version": 1, "autohide": false, "notes": {"by": "hand"},
            "general": {"hotkey": "Ctrl+Alt+H", "language": "nl", "extra": 1}}"#,
    );
    let document = Document::from_file(old, CHAIN);
    let settings = document.settings();
    assert_eq!(settings.general.mode, Mode::AlwaysVisible);
    assert_eq!(settings.general.language, Language::Dutch);
    assert_eq!(
        settings.shortcuts.toggle.map(|s| s.to_string()).as_deref(),
        Some("Ctrl+Alt+H")
    );
    // What no step and no section knows is still there, where it was.
    let saved = document.to_json();
    assert_eq!(saved.lookup("version").and_then(Value::as_u64), Some(3));
    assert_eq!(
        saved.lookup("notes.by").and_then(Value::as_str),
        Some("hand")
    );
    assert_eq!(
        saved.lookup("general.extra").and_then(Value::as_i64),
        Some(1)
    );
    assert_eq!(saved.lookup("general.hotkey"), None);
    assert_eq!(saved.lookup("autohide"), None);
    let keys: Vec<&str> = saved.as_object().unwrap().keys().collect();
    assert_eq!(keys[..3], ["version", "notes", "general"]);

    // Reading the saved file again changes nothing more.
    let again = Document::from_file(saved.as_object().unwrap().clone(), CHAIN);
    assert_eq!(again, document);
    assert_eq!(again.to_text(), document.to_text());
}

#[test]
fn the_real_chain_stamps_the_current_version_and_changes_nothing_else() {
    assert_eq!(CURRENT_VERSION, 1);
    assert!(STEPS.is_empty());

    let mut file = object(r#"{"general": {"mode": "always_visible"}, "x": [1]}"#);
    run(&mut file, STEPS);
    assert_eq!(
        to_compact(&Value::Object(file)),
        r#"{"general":{"mode":"always_visible"},"x":[1],"version":1}"#
    );

    let mut newer = object(r#"{"version": 2, "x": 1}"#);
    run(&mut newer, STEPS);
    assert_eq!(to_compact(&Value::Object(newer)), r#"{"version":2,"x":1}"#);
}

#[test]
fn a_new_file_carries_the_current_version_first() {
    let fresh = Document::default().to_json();
    assert_eq!(
        fresh.get("version").and_then(Value::as_u64),
        Some(u64::from(CURRENT_VERSION))
    );
    assert_eq!(fresh.as_object().unwrap().keys().next(), Some("version"));
}
