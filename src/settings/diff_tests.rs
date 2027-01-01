//! Telling which settings changed.

use super::appearance::{Bubble, Colours, Surface};
use super::general::{Language, Mode};
use super::home::{Layout, Widget};
use super::pages::{Page, PageOrder};
use super::shortcut::Shortcut;
use super::*;
use crate::json::Value;

/// One change the user could make in the settings window.
type Edit = fn(&mut Settings);

#[test]
fn equal_settings_have_no_changes() {
    assert!(diff(&Settings::default(), &Settings::default()).is_empty());
    let mut chosen = Settings::default();
    chosen.general.mode = Mode::AlwaysVisible;
    assert!(diff(&chosen, &chosen.clone()).is_empty());
}

#[test]
fn each_changed_setting_is_named_on_its_own() {
    let old = Settings::default();
    let cases: [(Edit, Change); 13] = [
        (
            |s| s.general.mode = Mode::AlwaysVisible,
            Change::General(general::Field::Mode),
        ),
        (
            |s| s.general.language = Language::Dutch,
            Change::General(general::Field::Language),
        ),
        (
            |s| s.general.start_with_windows = true,
            Change::General(general::Field::StartWithWindows),
        ),
        (
            |s| s.general.explorer_menu = true,
            Change::General(general::Field::ExplorerMenu),
        ),
        (
            |s| s.appearance.colours = Colours::Light,
            Change::Appearance(appearance::Field::Colours),
        ),
        (
            |s| s.appearance.bubble = Bubble::Glass,
            Change::Appearance(appearance::Field::Bubble),
        ),
        (
            |s| s.shortcuts.toggle = Some(Shortcut::CLIPBOARD),
            Change::Shortcuts(shortcuts::Field::Toggle),
        ),
        (
            |s| s.shortcuts.clipboard = Some(Shortcut::TOGGLE),
            Change::Shortcuts(shortcuts::Field::Clipboard),
        ),
        (
            |s| s.appearance.surface = Surface::Glass,
            Change::Appearance(appearance::Field::Surface),
        ),
        (
            |s| s.pages.order = PageOrder::new([Page::Focus]),
            Change::Pages(pages::Field::Order),
        ),
        (
            |s| s.pages.set_enabled(Page::Ai, false),
            Change::Pages(pages::Field::Disabled),
        ),
        (
            |s| s.home.layout = Layout::Fixed,
            Change::Home(home::Field::Layout),
        ),
        (
            |s| s.home.put(1, Widget::Notes),
            Change::Home(home::Field::Middle),
        ),
    ];
    for (change, expected) in cases {
        let mut new = old.clone();
        change(&mut new);
        assert_eq!(diff(&old, &new), [expected]);
        assert_eq!(diff(&new, &old), [expected]);
    }
}

#[test]
fn several_changes_come_in_the_order_of_the_sections() {
    let old = Settings::default();
    let mut new = old.clone();
    new.pages.set_enabled(Page::Tray, false);
    new.appearance.surface = Surface::Solid;
    new.general.start_with_windows = true;
    new.general.mode = Mode::AlwaysVisible;
    assert_eq!(
        diff(&old, &new),
        [
            Change::General(general::Field::Mode),
            Change::General(general::Field::StartWithWindows),
            Change::Appearance(appearance::Field::Surface),
            Change::Pages(pages::Field::Disabled),
        ]
    );
}

#[test]
fn setting_new_settings_tells_what_changed_and_keeps_them() {
    let mut document = Document::default();
    let mut chosen = document.settings().clone();
    chosen.appearance.surface = Surface::Glass;
    assert_eq!(
        document.set(chosen.clone()),
        [Change::Appearance(appearance::Field::Surface)]
    );
    assert_eq!(document.settings(), &chosen);
    assert!(document.set(chosen).is_empty());
    let stored = document.to_json();
    assert_eq!(
        stored.lookup("appearance.surface").and_then(Value::as_str),
        Some("glass")
    );
}
