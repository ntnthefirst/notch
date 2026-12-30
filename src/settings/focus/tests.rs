use super::*;
use crate::settings::{Document, Settings};

#[test]
fn a_file_without_the_section_gets_the_defaults() {
    let read = Document::parse(br#"{"version": 1}"#).unwrap();
    let focus = &read.settings().focus;
    assert_eq!(focus, &Focus::default());
    assert_eq!(focus.length.minutes(), 25);
    assert!(focus.hold_notifications);
    assert!(focus.distracting.names().contains(&"discord".to_owned()));
}

#[test]
fn what_was_chosen_survives_the_file() {
    let mut settings = Settings::default();
    settings.focus.length = Length::Long;
    settings.focus.distracting = Apps::new(["Steam.exe", "steam", ""]);
    settings.focus.hold_notifications = false;
    assert_eq!(settings.focus.distracting.names(), ["steam"]);
    let mut document = Document::default();
    document.set(settings.clone());
    let again = Document::parse(document.to_text().as_bytes()).unwrap();
    assert_eq!(again.settings(), &settings);
}

#[test]
fn an_empty_list_stays_empty_and_a_bad_one_is_the_default() {
    let none = Document::parse(br#"{"focus": {"distracting": []}}"#).unwrap();
    assert!(none.settings().focus.distracting.names().is_empty());
    let bad = Document::parse(br#"{"focus": {"distracting": 4, "length": "7"}}"#).unwrap();
    assert_eq!(bad.settings().focus, Focus::default());
}
