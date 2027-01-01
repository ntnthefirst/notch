use super::appearance::Surface;
use super::general::{Language, Mode};
use super::home::{Layout, Widget};
use super::pages::{Page, PageOrder};
use super::shortcut::Shortcut;
use super::*;
use crate::json::to_compact;

fn document(text: &str) -> Document {
    match Document::parse(text.as_bytes()) {
        Some(document) => document,
        None => panic!("{text} should be a settings file"),
    }
}

fn settings(text: &str) -> Settings {
    document(text).settings().clone()
}

/// The part of a saved file at `path`, on one line.
fn saved(document: &Document, path: &str) -> String {
    document
        .to_json()
        .lookup(path)
        .map(to_compact)
        .unwrap_or_default()
}

fn shortcut(text: &str) -> Shortcut {
    Shortcut::parse(text).unwrap()
}

#[test]
fn the_defaults_are_the_documented_ones() {
    let defaults = Settings::default();
    assert_eq!(defaults.general.mode, Mode::AutoHide);
    assert_eq!(defaults.general.language, Language::System);
    assert!(!defaults.general.start_with_windows);
    assert!(!defaults.general.explorer_menu);
    assert!(!defaults.general.first_run_done);
    assert_eq!(defaults.pages.opening(), Page::Home);
    assert_eq!(defaults.shortcuts.toggle, Some(shortcut("Ctrl+Alt+N")));
    assert_eq!(defaults.shortcuts.clipboard, Some(shortcut("Ctrl+Alt+V")));
    assert_eq!(defaults.appearance.surface, Surface::Automatic);
    assert_eq!(defaults.pages.visible(), Page::ALL);
    assert_eq!(Document::default().settings(), &defaults);
}

#[test]
fn a_new_settings_file_spells_out_every_setting() {
    let fresh = Document::default();
    assert_eq!(
        saved(&fresh, "general"),
        concat!(
            r#"{"mode":"auto_hide","language":"system","#,
            r#""start_with_windows":false,"explorer_menu":false,"offer_downloads":true,"first_run_done":false}"#
        )
    );
    assert_eq!(
        saved(&fresh, "shortcuts"),
        r#"{"toggle":"Ctrl+Alt+N","clipboard":"Ctrl+Alt+V"}"#
    );
    assert_eq!(
        saved(&fresh, "appearance"),
        r#"{"colours":"automatic","surface":"automatic","bubble":"white"}"#
    );
    assert_eq!(
        saved(&fresh, "pages"),
        concat!(
            r#"{"order":["home","calendar","media","tray","clipboard","notes","calls","#,
            r#""notifications","ai","widgets","focus","mail"],"disabled":[],"opens":"first","only_useful":true,"remember":true,"last":"first"}"#
        )
    );
    assert_eq!(
        saved(&fresh, "home"),
        r#"{"layout":"automatic","left":"music","middle":"calendar","right":"now"}"#
    );
    let text = fresh.to_text();
    assert!(
        text.starts_with("{\n  \"version\": 1,\n  \"general\": {\n    \"mode\": \"auto_hide\",\n")
    );
    assert!(text.ends_with("}\n"));
}

#[test]
fn a_file_with_nothing_in_it_is_all_defaults() {
    assert_eq!(settings("{}"), Settings::default());
    assert_eq!(settings(r#"{"version": 1}"#), Settings::default());
    assert_eq!(
        settings(r#"{"general": {}, "pages": {}}"#),
        Settings::default()
    );
}

#[test]
fn every_setting_reads_from_the_file() {
    let read = settings(
        r#"{
            "version": 1,
            "general": {"mode": "always_visible", "language": "en", "start_with_windows": true,
                        "explorer_menu": true},
            "shortcuts": {"toggle": "Ctrl+Shift+F9", "clipboard": "Win+Alt+V"},
            "appearance": {"surface": "solid"},
            "pages": {"order": ["media", "home"], "disabled": ["ai", "calls"]}
        }"#,
    );
    assert_eq!(read.general.mode, Mode::AlwaysVisible);
    assert_eq!(read.general.language, Language::English);
    assert!(read.general.start_with_windows);
    assert!(read.general.explorer_menu);
    assert_eq!(read.shortcuts.toggle, Some(shortcut("Ctrl+Shift+F9")));
    assert_eq!(read.shortcuts.clipboard, Some(shortcut("Alt+Win+V")));
    assert_eq!(read.appearance.surface, Surface::Solid);
    assert_eq!(
        read.pages.visible()[..3],
        [Page::Media, Page::Home, Page::Calendar]
    );
    assert!(!read.pages.is_enabled(Page::Ai) && !read.pages.is_enabled(Page::Calls));
}

#[test]
fn missing_keys_keep_their_defaults() {
    let read =
        settings(r#"{"general": {"language": "nl"}, "shortcuts": {"clipboard": "Ctrl+F2"}}"#);
    let defaults = Settings::default();
    assert_eq!(read.general.language, Language::Dutch);
    assert_eq!(read.general.mode, defaults.general.mode);
    assert_eq!(
        read.general.start_with_windows,
        defaults.general.start_with_windows
    );
    assert_eq!(read.shortcuts.clipboard, Some(shortcut("Ctrl+F2")));
    assert_eq!(read.shortcuts.toggle, defaults.shortcuts.toggle);
    assert_eq!(read.appearance, defaults.appearance);
    assert_eq!(read.pages, defaults.pages);
}

#[test]
fn a_value_of_the_wrong_type_costs_only_its_own_field() {
    let read = settings(
        r#"{
            "general": {"mode": 5, "language": "nl", "start_with_windows": "yes",
                        "explorer_menu": 1},
            "shortcuts": {"toggle": ["Ctrl", "Alt", "N"], "clipboard": "Ctrl+Shift+V"},
            "appearance": {"surface": {"kind": "glass"}}
        }"#,
    );
    assert_eq!(read.general.mode, Mode::AutoHide);
    assert_eq!(read.general.language, Language::Dutch);
    assert!(!read.general.start_with_windows);
    assert!(!read.general.explorer_menu);
    assert_eq!(read.shortcuts.toggle, Some(Shortcut::TOGGLE));
    assert_eq!(read.shortcuts.clipboard, Some(shortcut("Ctrl+Shift+V")));
    assert_eq!(read.appearance.surface, Surface::Automatic);
}

#[test]
fn a_value_the_setting_does_not_allow_costs_only_its_own_field() {
    let read = settings(
        r#"{
            "general": {"mode": "sometimes", "language": "fr", "start_with_windows": true},
            "shortcuts": {"toggle": "Shift+N", "clipboard": "Ctrl+Alt+Plus"},
            "appearance": {"surface": "Glass"}
        }"#,
    );
    assert_eq!(read.general.mode, Mode::AutoHide);
    assert_eq!(read.general.language, Language::System);
    assert!(read.general.start_with_windows);
    assert_eq!(read.shortcuts, Settings::default().shortcuts);
    // Codes are exact: "Glass" is not "glass".
    assert_eq!(read.appearance.surface, Surface::Automatic);

    let read = settings(r#"{"general": {"mode": "always_visible", "language": 0}}"#);
    assert_eq!(read.general.mode, Mode::AlwaysVisible);
    assert_eq!(read.general.language, Language::System);
}

#[test]
fn a_section_that_is_no_object_is_all_defaults_and_the_others_still_count() {
    let read = settings(
        r#"{"general": "broken", "shortcuts": [], "pages": null,
            "appearance": {"surface": "solid"}}"#,
    );
    let defaults = Settings::default();
    assert_eq!(read.general, defaults.general);
    assert_eq!(read.shortcuts, defaults.shortcuts);
    assert_eq!(read.pages, defaults.pages);
    assert_eq!(read.appearance.surface, Surface::Solid);
}

#[test]
fn unknown_keys_survive_a_save_in_their_place() {
    let text = r##"{
        "$comment": "edited by hand",
        "general": {"note": [1, {"deep": null}], "mode": "always_visible", "later": 1.50},
        "holograms": {"on": true, "id": 123456789012345678901234567890},
        "version": 1,
        "appearance": {"surface": "glass", "tint": "#102030"},
        "last": []
    }"##;
    let mut document = document(text);
    let mut changed = document.settings().clone();
    changed.general.language = Language::Dutch;
    changed.appearance.surface = Surface::Solid;
    document.set(changed);

    let file = document.to_json();
    let keys: Vec<&str> = file.as_object().unwrap().keys().collect();
    assert_eq!(
        keys[..6],
        [
            "$comment",
            "general",
            "holograms",
            "version",
            "appearance",
            "last"
        ]
    );
    assert_eq!(
        saved(&document, "general"),
        concat!(
            r#"{"note":[1,{"deep":null}],"mode":"always_visible","later":1.50,"#,
            r#""language":"nl","start_with_windows":false,"explorer_menu":false,"offer_downloads":true,"first_run_done":false}"#
        )
    );
    assert_eq!(
        saved(&document, "appearance"),
        r##"{"surface":"solid","tint":"#102030","colours":"automatic","bubble":"white"}"##
    );
    assert_eq!(
        saved(&document, "holograms"),
        r#"{"on":true,"id":123456789012345678901234567890}"#
    );
    assert_eq!(saved(&document, "$comment"), r#""edited by hand""#);
    assert_eq!(saved(&document, "last"), "[]");
}

#[test]
fn a_save_writes_usable_values_over_unusable_ones() {
    let document = document(r#"{"general": {"mode": "sometimes", "keep": 1}, "appearance": 5}"#);
    assert_eq!(
        saved(&document, "general"),
        concat!(
            r#"{"mode":"auto_hide","keep":1,"language":"system","#,
            r#""start_with_windows":false,"explorer_menu":false,"offer_downloads":true,"first_run_done":false}"#
        )
    );
    assert_eq!(
        saved(&document, "appearance"),
        r#"{"colours":"automatic","surface":"automatic","bubble":"white"}"#
    );
}

#[test]
fn what_is_saved_reads_back_the_same() {
    let mut document = Document::default();
    let mut chosen = Settings::default();
    chosen.general.mode = Mode::AlwaysVisible;
    chosen.general.language = Language::English;
    chosen.general.start_with_windows = true;
    chosen.general.explorer_menu = true;
    chosen.shortcuts.toggle = Some(shortcut("Ctrl+Shift+Win+F12"));
    chosen.shortcuts.clipboard = Some(shortcut("Alt+Insert"));
    chosen.appearance.surface = Surface::Glass;
    chosen.pages.order = PageOrder::new([Page::Focus, Page::Notes]);
    chosen.pages.set_enabled(Page::Home, false);
    chosen.home.layout = Layout::Fixed;
    chosen.home.put(0, Widget::Battery);
    document.set(chosen.clone());

    let text = document.to_text();
    let again = Document::parse(text.as_bytes()).unwrap();
    assert_eq!(again.settings(), &chosen);
    assert_eq!(again.to_text(), text);
}

#[test]
fn a_file_from_a_newer_version_keeps_its_version_and_what_this_one_does_not_know() {
    let document = document(
        r#"{"version": 7, "general": {"mode": "always_visible", "density": "compact"},
            "appearance": {"surface": "mica"}, "holograms": {"on": true}}"#,
    );
    assert_eq!(document.settings().general.mode, Mode::AlwaysVisible);
    assert_eq!(document.settings().appearance.surface, Surface::Automatic);
    assert_eq!(saved(&document, "version"), "7");
    assert_eq!(saved(&document, "general.density"), r#""compact""#);
    assert_eq!(saved(&document, "holograms"), r#"{"on":true}"#);
}

#[test]
fn a_widget_this_version_does_not_have_falls_back_to_the_one_of_its_place() {
    let document = document(
        r#"{"home": {"layout": "fixed", "left": "weather", "middle": "notes", "right": 3}}"#,
    );
    let home = &document.settings().home;
    assert_eq!(home.layout, Layout::Fixed);
    assert_eq!(home.places(), [Widget::Music, Widget::Notes, Widget::Now]);
}

#[test]
fn text_that_is_no_json_object_is_no_settings_file() {
    let not_files: [&[u8]; 9] = [
        b"",
        b"   ",
        b"[]",
        b"\"settings\"",
        b"null",
        b"{\"general\": }",
        b"{\"general\": {}, }",
        b"{\"a\": 1, \"a\": 2}",
        b"{\"general\": \"\xff\"}",
    ];
    for bytes in not_files {
        assert_eq!(
            Document::parse(bytes),
            None,
            "{}",
            String::from_utf8_lossy(bytes)
        );
    }
}

#[test]
fn a_file_saved_by_a_windows_editor_with_a_byte_order_mark_is_read() {
    let read = Document::parse(b"\xEF\xBB\xBF{\"appearance\": {\"surface\": \"solid\"}}").unwrap();
    assert_eq!(read.settings().appearance.surface, Surface::Solid);
}

#[test]
fn a_section_reports_its_key() {
    assert_eq!(general::General::KEY, "general");
    assert_eq!(shortcuts::Shortcuts::KEY, "shortcuts");
    assert_eq!(appearance::Appearance::KEY, "appearance");
    assert_eq!(pages::Pages::KEY, "pages");
    let file = Document::default().to_json();
    for key in ["general", "shortcuts", "appearance", "pages"] {
        assert!(
            file.get(key)
                .is_some_and(|section| section.as_object().is_some()),
            "{key}"
        );
    }
}
