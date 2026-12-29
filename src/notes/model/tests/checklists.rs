//! Checklists as the user makes and ticks them: by typing, with Enter and
//! with a click on a box.

use super::*;

/// What is done to a note in a test.
#[derive(Clone, Copy, Debug)]
enum Do {
    /// Typed one character at a time, as from a keyboard.
    Type(&'static str),
    Enter,
    /// A click on the box of the line that holds this place.
    Toggle(usize),
    Undo,
}
use Do::{Enter, Toggle, Type, Undo};

/// Notes with one note that holds the text of `picture`, exactly, with its
/// caret where the picture has a `|`.
fn pictured(picture: &str) -> (Notes, NoteId) {
    let caret = picture.find('|').unwrap();
    let text = picture.replacen('|', "", 1);
    let mut notes = Notes::default();
    let id = notes.create(T0);
    note(&mut notes, id).edit(T0, |editor| {
        editor.set_text(&text);
        editor.set_caret(caret, false);
    });
    (notes, id)
}

fn perform(note: &mut Note, now_ms: u64, action: Do) {
    match action {
        Type(text) => {
            for c in text.chars() {
                note.type_text(now_ms, c.encode_utf8(&mut [0; 4]));
            }
        }
        Enter => {
            note.press_enter(now_ms);
        }
        Toggle(at) => {
            note.toggle_check(now_ms, at);
        }
        Undo => {
            note.edit(now_ms, Editor::undo);
        }
    }
}

fn check(cases: &[(&str, &[Do], &str)]) {
    for (start, actions, end) in cases {
        let (mut notes, id) = pictured(start);
        let note = note(&mut notes, id);
        for action in *actions {
            perform(note, T0 + 1, *action);
        }
        assert_eq!(drawn(note), *end, "{start:?} {actions:?}");
    }
}

#[test]
fn a_dash_or_two_brackets_at_the_start_of_a_line_become_a_box() {
    check(&[
        ("|", &[Type("- ")], "[ ] |"),
        ("|", &[Type("- melk")], "[ ] melk|"),
        ("|", &[Type("[]")], "[ ]|"),
        ("|", &[Type("[] melk")], "[ ] melk|"),
        (
            "Boodschappen\n|",
            &[Type("- brood")],
            "Boodschappen\n[ ] brood|",
        ),
        ("een\r\n|", &[Type("[]")], "een\r\n[ ]|"),
        // Indented lists keep their indent.
        ("  |", &[Type("- a")], "  [ ] a|"),
        ("\t|", &[Type("[]")], "\t[ ]|"),
        // In front of what a line already says.
        ("|melk", &[Type("- ")], "[ ] |melk"),
        ("kaas\n|melk\nbrood", &[Type("[]")], "kaas\n[ ]|melk\nbrood"),
    ]);
}

#[test]
fn a_dash_anywhere_else_stays_a_dash() {
    check(&[
        ("|", &[Type("-")], "-|"),
        ("|", &[Type("-melk")], "-melk|"),
        ("|", &[Type("a - b")], "a - b|"),
        ("9 |", &[Type("- 5")], "9 - 5|"),
        ("|", &[Type("[")], "[|"),
        ("|", &[Type("a[]")], "a[]|"),
        ("|", &[Type("-- ")], "-- |"),
    ]);
    // A line that comes in as a whole is not the typing of a marker.
    let (mut notes, id) = pictured("|");
    let note = note(&mut notes, id);
    note.type_text(T0, "- melk halen");
    assert_eq!(drawn(note), "- melk halen|");
}

#[test]
fn undo_gives_back_what_was_typed_before_it_became_a_box() {
    check(&[
        ("|", &[Type("- "), Undo], "- |"),
        ("|", &[Type("- "), Undo, Undo], "|"),
        ("|", &[Type("[]"), Undo], "[]|"),
        ("|", &[Type("- melk"), Undo], "[ ] |"),
        ("|", &[Type("- melk"), Undo, Undo], "- |"),
        // Typing on after the undo leaves the dash a dash.
        ("|", &[Type("- "), Undo, Type("x")], "- x|"),
    ]);
}

#[test]
fn enter_on_an_item_starts_the_next_one() {
    check(&[
        ("[ ] melk|", &[Enter], "[ ] melk\n[ ] |"),
        ("[ ] melk|", &[Enter, Type("brood")], "[ ] melk\n[ ] brood|"),
        // The new item is open, also behind one that is done.
        ("[x] melk|", &[Enter], "[x] melk\n[ ] |"),
        ("  [ ] a|", &[Enter], "  [ ] a\n  [ ] |"),
        // In the middle of an item, the rest goes to the new one.
        ("[ ] melk| en brood", &[Enter], "[ ] melk\n[ ] | en brood"),
        ("[ ] a|\n[ ] b", &[Enter], "[ ] a\n[ ] |\n[ ] b"),
        ("[ ] melk|", &[Enter, Undo], "[ ] melk|"),
        // A whole list, typed from nothing.
        (
            "|",
            &[Type("- melk"), Enter, Type("brood"), Enter, Type("kaas")],
            "[ ] melk\n[ ] brood\n[ ] kaas|",
        ),
    ]);
}

#[test]
fn enter_on_an_empty_item_ends_the_list() {
    check(&[
        ("[ ] melk\n[ ] |", &[Enter], "[ ] melk\n|"),
        ("[ ] melk\n[ ]|", &[Enter], "[ ] melk\n|"),
        ("  [ ] |", &[Enter], "  |"),
        ("[ ] melk\n[ ] |", &[Enter, Enter], "[ ] melk\n\n|"),
        ("[ ] melk\n[ ] |", &[Enter, Undo], "[ ] melk\n[ ] |"),
        (
            "[ ] melk|",
            &[Enter, Enter, Type("klaar")],
            "[ ] melk\nklaar|",
        ),
    ]);
}

#[test]
fn enter_anywhere_else_is_a_plain_new_line() {
    check(&[
        ("|", &[Enter], "\n|"),
        ("melk|", &[Enter], "melk\n|"),
        ("me|lk", &[Enter], "me\n|lk"),
        // Before the item, the line is pushed down as it is.
        ("|[ ] melk", &[Enter], "\n|[ ] melk"),
        ("[ |] melk", &[Enter], "[ \n|] melk"),
    ]);
    // With a selection, Enter replaces it and makes no new item.
    let (mut notes, id) = pictured("[ ] melk|");
    let note = note(&mut notes, id);
    note.edit(T0, |editor| editor.set_caret(4, true));
    assert!(note.press_enter(T0));
    assert_eq!(drawn(note), "[ ] \n|");
}

#[test]
fn a_click_on_a_box_ticks_and_unticks_it() {
    check(&[
        ("|[ ] melk", &[Toggle(0)], "|[x] melk"),
        ("[ ] melk|", &[Toggle(5)], "[x] melk|"),
        ("[x] melk|", &[Toggle(8)], "[ ] melk|"),
        ("[X] melk|", &[Toggle(1)], "[ ] melk|"),
        ("[ ] a|", &[Toggle(0), Toggle(0)], "[ ] a|"),
        ("[ ] a|", &[Toggle(0), Undo], "[ ] a|"),
        // Only the line that was clicked, and the caret stays put.
        (
            "[ ] een\n[ ] tw|ee\n[ ] drie",
            &[Toggle(8)],
            "[ ] een\n[x] tw|ee\n[ ] drie",
        ),
        ("a\r\n  [ ] b|", &[Toggle(7)], "a\r\n  [x] b|"),
        // The caret may stand right in the box.
        ("[| ] a", &[Toggle(0)], "[|x] a"),
        ("[x|] a", &[Toggle(0)], "[ |] a"),
    ]);
}

#[test]
fn a_click_on_a_plain_line_changes_nothing() {
    let (mut notes, id) = pictured("Boodschappen\n[ ] melk|");
    let note = note(&mut notes, id);
    let unsaved = note.unsaved();
    assert!(!note.toggle_check(T0 + 9, 3));
    assert_eq!(drawn(note), "Boodschappen\n[ ] melk|");
    assert_eq!(note.unsaved(), unsaved);
    assert_eq!(note.edited_ms(), T0);

    // A tick is a change of the text like any other.
    assert!(note.toggle_check(T0 + 9, 13));
    assert_eq!(note.edited_ms(), T0 + 9);
    assert_ne!(note.unsaved(), unsaved);
}

#[test]
fn the_boxes_of_a_note_are_listed_for_drawing() {
    let (notes, id) = one("Boodschappen\n[ ] melk\n[x] brood\nen verder niets");
    let note = notes.get(id).unwrap();
    let boxes: Vec<(&str, bool)> = note
        .check_lines()
        .iter()
        .map(|check| (&note.text()[check.item.clone()], check.done))
        .collect();
    assert_eq!(boxes, [("melk", false), ("brood", true)]);
    assert_eq!(note.title(), "Boodschappen");
}
