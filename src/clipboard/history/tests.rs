use super::*;
use crate::clipboard::item::{Content, CopiedText, Image, PixelHandle, RichFormat, RichText};
use crate::clipboard::privacy::{Decision, Signals, decide};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// A permit the way the app gets one: from a decision over signals that
/// forbid nothing.
fn permit() -> Permit {
    match decide(&Signals::default()) {
        Decision::Record(permit) => permit,
        Decision::Skip(refusal) => panic!("nothing was signalled, yet refused: {refusal:?}"),
    }
}

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

fn capture(content: Content) -> Capture {
    Capture {
        content,
        copied_at: at(100),
        source_app: None,
    }
}

fn image(handle: u64, byte_len: usize) -> Content {
    Content::Image(Image {
        width: 10,
        height: 10,
        pixels: PixelHandle(handle),
        byte_len,
    })
}

fn add(history: &mut History, text: &str) -> Added {
    match history.add(permit(), capture(Content::text(text))) {
        Ok(added) => added,
        Err(skipped) => panic!("not added: {skipped:?}"),
    }
}

fn texts(history: &History) -> Vec<&str> {
    history.items().iter().filter_map(Item::text).collect()
}

fn small(max_items: usize) -> History {
    History::new(Limits {
        max_items,
        ..Limits::default()
    })
}

#[test]
fn the_newest_item_comes_first() {
    let mut history = History::default();
    assert!(history.is_empty());
    add(&mut history, "een");
    add(&mut history, "twee");
    add(&mut history, "drie");
    assert_eq!(texts(&history), ["drie", "twee", "een"]);
    assert_eq!(history.len(), 3);
}

#[test]
fn every_item_gets_its_own_name() {
    let mut history = History::default();
    let first = add(&mut history, "een").id;
    let second = add(&mut history, "twee").id;
    assert_ne!(first, second);
    assert_eq!(history.get(first).and_then(Item::text), Some("een"));
    history.delete(first);
    let third = add(&mut history, "drie").id;
    assert_ne!(third, first);
    assert_ne!(third, second);
    assert!(history.get(first).is_none());
}

#[test]
fn copying_the_same_again_moves_it_to_the_front() {
    let mut history = History::default();
    let first = add(&mut history, "een");
    add(&mut history, "twee");
    add(&mut history, "drie");
    let again = add(&mut history, "een");
    assert_eq!(texts(&history), ["een", "drie", "twee"]);
    assert_eq!(again.id, first.id);
    assert!(again.known && !first.known);
    assert!(again.evicted.is_empty());
}

#[test]
fn the_same_again_takes_the_newer_time_source_and_formatting() {
    let mut history = History::default();
    let id = add(&mut history, "abc").id;
    let newer = Capture {
        content: Content::Text(CopiedText {
            plain: "abc".to_owned(),
            rich: vec![RichText {
                format: RichFormat::Html,
                data: b"<b>abc</b>".to_vec(),
            }],
        }),
        copied_at: at(900),
        source_app: Some("Browser".to_owned()),
    };
    assert!(history.add(permit(), newer).is_ok());
    let item = history.get(id);
    assert_eq!(history.len(), 1);
    assert_eq!(item.map(Item::copied_at), Some(at(900)));
    assert_eq!(item.and_then(Item::source_app), Some("Browser"));
    assert_eq!(item.map(Item::byte_size), Some(13));
}

#[test]
fn text_that_differs_in_case_space_or_code_points_is_kept_apart() {
    let mut history = History::default();
    for text in ["abc", "ABC", "abc ", "\u{e9}", "e\u{301}"] {
        add(&mut history, text);
    }
    assert_eq!(history.len(), 5);
}

#[test]
fn pictures_and_files_are_known_again_too() {
    let mut history = History::default();
    let files = || Content::Files(vec![PathBuf::from(r"C:\a.txt"), PathBuf::from(r"C:\b.txt")]);
    for content in [
        image(1, 400),
        files(),
        image(2, 400),
        image(1, 400),
        files(),
    ] {
        assert!(history.add(permit(), capture(content)).is_ok());
    }
    assert_eq!(history.len(), 3);
    assert!(history.items()[0].content().same_as(&files()));
    assert!(history.items()[1].content().same_as(&image(1, 400)));
}

#[test]
fn blank_content_is_skipped() {
    let mut history = History::default();
    for content in [
        Content::text(""),
        Content::text(" \r\n\t\u{a0}"),
        Content::Files(Vec::new()),
    ] {
        assert_eq!(history.add(permit(), capture(content)), Err(Skipped::Blank));
    }
    assert!(history.is_empty());
}

#[test]
fn the_oldest_items_leave_when_there_are_too_many() {
    let mut history = small(3);
    for text in ["een", "twee", "drie"] {
        assert!(add(&mut history, text).evicted.is_empty());
    }
    let added = add(&mut history, "vier");
    assert_eq!(texts(&history), ["vier", "drie", "twee"]);
    let evicted: Vec<_> = added.evicted.iter().filter_map(Item::text).collect();
    assert_eq!(evicted, ["een"]);
}

#[test]
fn the_oldest_items_leave_when_they_take_too_much_room() {
    let mut history = History::new(Limits {
        max_items: 100,
        max_bytes: 1_000,
        max_item_bytes: 1_000,
    });
    for handle in 1..=3 {
        assert!(history.add(permit(), capture(image(handle, 300))).is_ok());
    }
    assert_eq!(history.byte_size(), 900);
    let added = history.add(permit(), capture(image(4, 500)));
    let evicted: Vec<_> = added
        .iter()
        .flat_map(|added| &added.evicted)
        .map(|item| item.content().clone())
        .collect();
    assert_eq!(evicted, [image(1, 300), image(2, 300)]);
    assert_eq!(history.byte_size(), 800);
    assert_eq!(history.len(), 2);
}

#[test]
fn an_item_that_is_too_large_is_skipped_and_pushes_nothing_out() {
    let mut history = History::new(Limits {
        max_items: 100,
        max_bytes: 1_000,
        max_item_bytes: 400,
    });
    add(&mut history, "klein");
    let large = history.add(permit(), capture(image(1, 401)));
    assert_eq!(large, Err(Skipped::TooLarge));
    assert_eq!(texts(&history), ["klein"]);
    assert!(history.add(permit(), capture(image(1, 400))).is_ok());
}

#[test]
fn one_item_never_takes_more_than_the_whole_history_may() {
    let mut history = History::new(Limits {
        max_items: 100,
        max_bytes: 300,
        max_item_bytes: 400,
    });
    let large = history.add(permit(), capture(image(1, 350)));
    assert_eq!(large, Err(Skipped::TooLarge));
}

#[test]
fn pinned_items_stay_on_top_in_the_order_they_were_pinned() {
    let mut history = History::default();
    let een = add(&mut history, "een").id;
    add(&mut history, "twee");
    let drie = add(&mut history, "drie").id;
    assert!(history.set_pinned(drie, true));
    assert!(history.set_pinned(een, true));
    add(&mut history, "vier");
    assert_eq!(texts(&history), ["drie", "een", "vier", "twee"]);
    let pinned: Vec<_> = history.items().iter().map(Item::is_pinned).collect();
    assert_eq!(pinned, [true, true, false, false]);
}

#[test]
fn pinning_twice_changes_nothing() {
    let mut history = History::default();
    let een = add(&mut history, "een").id;
    let twee = add(&mut history, "twee").id;
    history.set_pinned(een, true);
    history.set_pinned(twee, true);
    assert!(history.set_pinned(een, true));
    assert_eq!(texts(&history), ["een", "twee"]);
    assert!(history.set_pinned(twee, false));
    assert!(history.set_pinned(twee, false));
    assert_eq!(texts(&history), ["een", "twee"]);
}

#[test]
fn an_item_that_loses_its_pin_becomes_the_first_of_the_rest() {
    let mut history = History::default();
    let een = add(&mut history, "een").id;
    let twee = add(&mut history, "twee").id;
    add(&mut history, "drie");
    history.set_pinned(een, true);
    history.set_pinned(twee, true);
    assert!(history.set_pinned(een, false));
    assert_eq!(texts(&history), ["twee", "een", "drie"]);
    assert_eq!(history.get(een).map(Item::is_pinned), Some(false));
}

#[test]
fn copying_a_pinned_item_again_leaves_it_in_place() {
    let mut history = History::default();
    let een = add(&mut history, "een").id;
    let twee = add(&mut history, "twee").id;
    history.set_pinned(een, true);
    history.set_pinned(twee, true);
    add(&mut history, "drie");
    let again = add(&mut history, "twee");
    assert!(again.known);
    assert_eq!(texts(&history), ["een", "twee", "drie"]);
    assert_eq!(history.get(twee).map(Item::is_pinned), Some(true));
}

#[test]
fn pinned_items_survive_the_limits() {
    let mut history = small(3);
    let een = add(&mut history, "een").id;
    history.set_pinned(een, true);
    for text in ["twee", "drie", "vier", "vijf"] {
        add(&mut history, text);
    }
    assert_eq!(texts(&history), ["een", "vijf", "vier"]);
}

#[test]
fn a_new_item_is_kept_even_when_pins_fill_the_history() {
    let mut history = small(2);
    for text in ["een", "twee"] {
        let id = add(&mut history, text).id;
        history.set_pinned(id, true);
    }
    let added = add(&mut history, "drie");
    assert!(added.evicted.is_empty());
    assert_eq!(texts(&history), ["een", "twee", "drie"]);
    let next = add(&mut history, "vier");
    let evicted: Vec<_> = next.evicted.iter().filter_map(Item::text).collect();
    assert_eq!(evicted, ["drie"]);
    assert_eq!(texts(&history), ["een", "twee", "vier"]);
}

#[test]
fn deleting_removes_one_item_pinned_or_not() {
    let mut history = History::default();
    let een = add(&mut history, "een").id;
    let twee = add(&mut history, "twee").id;
    history.set_pinned(een, true);
    assert_eq!(
        history.delete(een).as_ref().and_then(Item::text),
        Some("een")
    );
    assert_eq!(history.delete(een), None);
    assert_eq!(texts(&history), ["twee"]);
    assert!(history.delete(twee).is_some());
    assert!(history.is_empty());
}

#[test]
fn an_unknown_name_changes_nothing() {
    let mut history = History::default();
    let id = add(&mut history, "een").id;
    history.delete(id);
    assert!(!history.set_pinned(id, true));
    assert!(history.get(id).is_none());
    assert!(history.is_empty());
}

#[test]
fn clearing_keeps_the_pinned_items_and_hands_back_the_rest() {
    let mut history = History::default();
    let een = add(&mut history, "een").id;
    add(&mut history, "twee");
    assert!(history.add(permit(), capture(image(7, 400))).is_ok());
    history.set_pinned(een, true);
    let removed = history.clear();
    assert_eq!(texts(&history), ["een"]);
    assert_eq!(removed.len(), 2);
    assert!(removed[0].content().same_as(&image(7, 400)));
    assert!(history.clear().is_empty());
    assert_eq!(history.len(), 1);
}

#[test]
fn debug_output_never_shows_content() {
    let mut history = History::default();
    let added = add(&mut history, "geheim-wachtwoord");
    let shown = format!("{history:?} {added:?}");
    assert!(!shown.contains("geheim"), "{shown}");
}

#[test]
fn the_search_of_a_history_covers_its_items_in_order() {
    let mut history = History::default();
    let een = add(&mut history, "appel").id;
    add(&mut history, "peer");
    add(&mut history, "ananas");
    history.set_pinned(een, true);
    let everything = history.search(&Query::default());
    let shown: Vec<_> = everything
        .hits()
        .iter()
        .filter_map(|hit| hit.item.text())
        .collect();
    assert_eq!(shown, ["appel", "ananas", "peer"]);
    let found = history.search(&Query {
        text: "an",
        ..Query::default()
    });
    assert_eq!(found.first().and_then(Item::text), Some("ananas"));
}
