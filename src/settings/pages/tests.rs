use super::*;
use crate::json::parse;
use crate::settings::section::Section;

fn pages(text: &str) -> Pages {
    let value = parse(text).unwrap();
    Pages::read(value.as_object().unwrap())
}

fn codes(pages: &[Page]) -> Vec<&'static str> {
    pages.iter().map(|page| page.code()).collect()
}

const USUAL: [&str; 12] = [
    "home",
    "calendar",
    "media",
    "tray",
    "clipboard",
    "notes",
    "calls",
    "notifications",
    "ai",
    "widgets",
    "focus",
    "mail",
];

#[test]
fn by_default_every_page_is_on_in_the_usual_order() {
    let defaults = Pages::default();
    assert_eq!(codes(defaults.order.pages()), USUAL);
    assert!(defaults.disabled.pages().is_empty());
    assert_eq!(codes(&defaults.visible()), USUAL);
    assert!(Page::ALL.iter().all(|page| defaults.is_enabled(*page)));
}

#[test]
fn every_page_reads_back_from_its_own_code() {
    for page in Page::ALL {
        assert_eq!(Page::from_code(page.code()), Some(*page));
    }
    assert_eq!(Page::from_code("Home"), None);
    assert_eq!(Page::from_code("settings"), None);
}

#[test]
fn a_stored_order_is_used_as_it_is() {
    let stored = pages(
        r#"{"order": ["mail", "focus", "widgets", "ai", "notifications", "calls", "notes",
                      "clipboard", "tray", "media", "calendar", "home"]}"#,
    );
    let mut reversed = USUAL;
    reversed.reverse();
    assert_eq!(codes(stored.order.pages()), reversed);
}

#[test]
fn pages_missing_from_a_stored_order_follow_in_their_usual_order() {
    // As written by a version that only knew three pages.
    let stored = pages(r#"{"order": ["media", "home", "calendar"]}"#);
    assert_eq!(
        codes(stored.order.pages()),
        [
            "media",
            "home",
            "calendar",
            "tray",
            "clipboard",
            "notes",
            "calls",
            "notifications",
            "ai",
            "widgets",
            "focus",
            "mail"
        ]
    );
}

#[test]
fn bad_entries_in_an_order_are_skipped_one_by_one() {
    let stored =
        pages(r#"{"order": ["notes", "nonsense", 7, null, "notes", ["home"], "ai", "NOTES"]}"#);
    let order = codes(stored.order.pages());
    assert_eq!(order[..3], ["notes", "ai", "home"]);
    assert_eq!(order.len(), USUAL.len());
    for page in USUAL {
        assert_eq!(
            order.iter().filter(|code| **code == page).count(),
            1,
            "{page}"
        );
    }
}

#[test]
fn an_order_that_is_no_list_falls_back_to_the_usual_one() {
    for text in [
        r#"{"order": "home,media"}"#,
        r#"{"order": {"home": 1}}"#,
        r#"{"order": 3}"#,
        r#"{"order": null}"#,
        r#"{}"#,
    ] {
        assert_eq!(codes(pages(text).order.pages()), USUAL, "{text}");
    }
    assert_eq!(codes(pages(r#"{"order": []}"#).order.pages()), USUAL);
}

#[test]
fn switched_off_pages_are_read_and_kept_in_the_usual_order() {
    let stored = pages(r#"{"disabled": ["focus", "calls", "bogus", 1, "calls", "ai"]}"#);
    assert_eq!(codes(stored.disabled.pages()), ["calls", "ai", "focus"]);
    assert!(!stored.is_enabled(Page::Calls));
    assert!(stored.is_enabled(Page::Home));
    assert_eq!(
        codes(&stored.visible()),
        [
            "home",
            "calendar",
            "media",
            "tray",
            "clipboard",
            "notes",
            "notifications",
            "widgets",
            "mail"
        ]
    );
}

#[test]
fn a_disabled_list_that_is_no_list_switches_nothing_off() {
    for text in [
        r#"{"disabled": "calls"}"#,
        r#"{"disabled": true}"#,
        r#"{"disabled": {}}"#,
    ] {
        assert!(pages(text).disabled.pages().is_empty(), "{text}");
    }
}

#[test]
fn one_bad_field_does_not_cost_the_other() {
    let stored = pages(r#"{"order": "broken", "disabled": ["tray"]}"#);
    assert_eq!(codes(stored.order.pages()), USUAL);
    assert_eq!(codes(stored.disabled.pages()), ["tray"]);

    let stored = pages(r#"{"order": ["tray", "home"], "disabled": 5}"#);
    assert_eq!(codes(stored.order.pages())[..2], ["tray", "home"]);
    assert!(stored.disabled.pages().is_empty());
}

#[test]
fn the_visible_pages_follow_the_order_and_skip_what_is_off() {
    let mut chosen = Pages {
        order: PageOrder::new([Page::Clipboard, Page::Media, Page::Home]),
        ..Pages::default()
    };
    chosen.set_enabled(Page::Media, false);
    chosen.set_enabled(Page::Focus, false);
    let visible = codes(&chosen.visible());
    assert_eq!(visible[..3], ["clipboard", "home", "calendar"]);
    assert!(!visible.contains(&"media") && !visible.contains(&"focus"));

    chosen.set_enabled(Page::Media, true);
    assert_eq!(
        codes(&chosen.visible())[..3],
        ["clipboard", "media", "home"]
    );
    assert_eq!(codes(chosen.disabled.pages()), ["focus"]);
}

#[test]
fn with_every_page_off_the_home_page_still_shows() {
    let mut none = Pages::default();
    for page in Page::ALL {
        none.set_enabled(*page, false);
    }
    assert_eq!(none.disabled.pages().len(), Page::ALL.len());
    assert_eq!(none.visible(), [Page::Home]);
}

#[test]
fn switching_a_page_twice_changes_nothing_more() {
    let mut set = PageSet::default();
    set.set(Page::Notes, true);
    set.set(Page::Notes, true);
    set.set(Page::Home, true);
    assert_eq!(codes(set.pages()), ["home", "notes"]);
    assert_eq!(set, PageSet::new([Page::Notes, Page::Home, Page::Notes]));
    set.set(Page::Notes, false);
    set.set(Page::Notes, false);
    set.set(Page::Tray, false);
    assert_eq!(codes(set.pages()), ["home"]);
    assert!(set.contains(Page::Home) && !set.contains(Page::Notes));
}

#[test]
fn pages_are_written_as_lists_of_codes() {
    let mut chosen = Pages {
        order: PageOrder::new([Page::Ai, Page::Home]),
        ..Pages::default()
    };
    chosen.set_enabled(Page::Calls, false);
    let mut raw = crate::json::Object::new();
    chosen.write(&mut raw);
    assert_eq!(
        crate::json::to_compact(&Value::Object(raw.clone())),
        concat!(
            r#"{"order":["ai","home","calendar","media","tray","clipboard","notes","calls","#,
            r#""notifications","widgets","focus","mail"],"disabled":["calls"],"opens":"first","only_useful":true,"remember":true,"last":"first"}"#
        )
    );
    assert_eq!(Pages::read(&raw), chosen);
}

#[test]
fn changes_name_the_field_that_differs() {
    let usual = Pages::default();
    let mut other = usual.clone();
    assert!(usual.changed(&other).is_empty());
    other.set_enabled(Page::Tray, false);
    assert_eq!(usual.changed(&other), [Field::Disabled]);
    other.order = PageOrder::new([Page::Focus]);
    assert_eq!(usual.changed(&other), [Field::Order, Field::Disabled]);
}

#[test]
fn the_panel_opens_on_the_picked_page_while_it_shows() {
    let mut pages = Pages::default();
    assert_eq!(pages.opening(), Page::Home);
    pages.order = PageOrder::new([Page::Media]);
    assert_eq!(pages.opening(), Page::Media);
    pages.opens = Opens(Some(Page::Notes));
    assert_eq!(pages.opening(), Page::Notes);
    pages.set_enabled(Page::Notes, false);
    assert_eq!(pages.opening(), Page::Media);
}

#[test]
fn the_picked_page_is_stored_by_its_code() {
    for opens in [Opens(None), Opens(Some(Page::Ai))] {
        assert_eq!(Opens::from_json(&opens.to_json()), Some(opens));
    }
    assert_eq!(Opens::from_json(&Value::from("nowhere")), None);
}
