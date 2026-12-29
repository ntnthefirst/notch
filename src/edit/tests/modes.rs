//! One line or several, the length limit, and the queries.

use super::Key::{Backspace, Enter, Go, Paste, Shift, Type, Undo};
use super::Motion::{Down, Left, LineEnd, LineStart, Up};
use super::*;

fn line(picture: &str) -> Editor {
    field(Mode::SingleLine, picture)
}

#[test]
fn a_field_of_one_line_never_holds_a_line_break() {
    let mut editor = line("zoek|");
    assert!(!editor.break_line());
    press(&mut editor, &[Enter, Paste(" een\r\ntwee\tdrie\n")]);
    assert_eq!(picture(&editor), "zoek een twee drie |");
    assert_eq!(editor.line_starts(), [0]);
    press(&mut editor, &[Type("\n"), Type("\r")]);
    assert_eq!(picture(&editor), "zoek een twee drie   |");
    assert_sound(&editor);
}

#[test]
fn a_field_of_one_line_is_created_without_line_breaks() {
    let editor = Editor::with_text(Mode::SingleLine, "een\r\ntwee\ndrie\tvier");
    assert_eq!(editor.text(), "een twee drie vier");
    assert_eq!(editor.caret(), editor.len());
    let mut editor = Editor::new(Mode::SingleLine);
    editor.set_text("a\nb");
    assert_eq!(editor.text(), "a b");
}

#[test]
fn up_and_down_in_one_line_go_to_its_ends() {
    for (before, motion, after) in [
        ("ab|c", Up, "|abc"),
        ("ab|c", Down, "abc|"),
        ("ab|c", LineStart, "|abc"),
        ("ab|c", LineEnd, "abc|"),
    ] {
        let mut editor = line(before);
        press(&mut editor, &[Go(motion)]);
        assert_eq!(picture(&editor), after);
    }
}

#[test]
fn a_field_of_several_lines_keeps_the_text_it_is_given() {
    let text = "a\r\nb\n\nc\rd\0";
    let editor = Editor::with_text(Mode::MultiLine, text);
    assert_eq!(editor.text(), text);
    assert_eq!(editor.line_starts(), [0, 3, 5, 6, 8]);
    assert_eq!(editor.mode(), Mode::MultiLine);
    assert_eq!(Editor::new(Mode::MultiLine).line_starts(), [0]);
    assert_eq!(note("a\n|").line_starts(), [0, 2]);
}

#[test]
fn text_stops_growing_at_the_limit() {
    let mut editor = Editor::new(Mode::MultiLine).with_max_bytes(5);
    assert_eq!(editor.max_bytes(), 5);
    assert!(editor.insert("hallo wereld"));
    assert_eq!(picture(&editor), "hallo|");
    assert!(!editor.insert("!"));
    assert!(!editor.paste("meer"));
    assert!(!editor.break_line());
    assert_eq!(picture(&editor), "hallo|");
    // Room that a selection gives up can be used again.
    press(&mut editor, &[Shift(Left), Shift(Left), Type("xyz")]);
    assert_eq!(picture(&editor), "halxy|");
    press(&mut editor, &[Backspace, Backspace, Type("\u{e9}\u{e9}")]);
    assert_eq!(picture(&editor), "hal\u{e9}|");
}

#[test]
fn the_limit_never_cuts_a_character_in_two() {
    let flag = "\u{1f1e7}\u{1f1ea}";
    let mut editor = Editor::new(Mode::MultiLine).with_max_bytes(9);
    assert!(editor.insert("ab"));
    // Seven bytes are left: not enough for a whole flag.
    assert!(!editor.insert(flag));
    assert!(editor.insert("e\u{301}e\u{301}e\u{301}"));
    assert_eq!(editor.text(), "abe\u{301}e\u{301}");
    assert_eq!(editor.len(), 8);
    assert!(!editor.insert("\u{e9}"));
    assert!(editor.insert("!"));
    assert_eq!(editor.len(), 9);
}

#[test]
fn text_longer_than_the_limit_stays_and_can_only_shrink() {
    let mut editor = Editor::with_text(Mode::MultiLine, "veel te lang").with_max_bytes(4);
    assert_eq!(editor.text(), "veel te lang");
    assert!(!editor.insert("x"));
    assert!(editor.backspace());
    assert!(!editor.insert("x"));
    press(&mut editor, &[Key::All, Type("kort en bondig")]);
    assert_eq!(picture(&editor), "kort|");
    press(&mut editor, &[Undo]);
    assert_eq!(editor.text(), "veel te lan");
}

#[test]
fn text_without_anything_a_field_takes_changes_nothing() {
    let mut editor = note("a^bc|d");
    let before = editor.revision();
    assert!(!editor.insert("\0\u{7}"));
    assert!(!editor.paste(""));
    assert_eq!(picture(&editor), "a^bc|d");
    assert_eq!(editor.revision(), before);
    assert!(!editor.can_undo());
}

#[test]
fn replace_snaps_to_whole_characters_and_stays_inside_the_text() {
    let flag = "\u{1f1e7}\u{1f1ea}";
    let mut editor = Editor::with_text(Mode::MultiLine, &format!("a{flag}b"));
    // Half the flag is named; the whole flag goes.
    assert!(editor.replace(3..6, "x"));
    assert_eq!(picture(&editor), "axb|");
    assert!(editor.replace(2..99, "yz"));
    assert_eq!(picture(&editor), "axyz|");
    assert!(!editor.replace(2..2, ""));
    // A range written backwards counts as empty, at its start.
    let backwards = std::ops::Range { start: 3, end: 1 };
    assert!(editor.replace(backwards, "-"));
    assert_eq!(picture(&editor), "axy-z|");
    assert_sound(&editor);
}

#[test]
fn replace_keeps_the_caret_and_selection_where_they_belong() {
    let cases = [
        // Before the change: nothing moves.
        ("a|b[ ]c", 2..5, "[x]", "a|b[x]c"),
        // Behind it: moves along with the text.
        ("ab[ ]c|", 2..5, "", "abc|"),
        ("ab[ ]c|", 2..5, "[xxx]", "ab[xxx]c|"),
        // At its end: stays behind the new text.
        ("- |", 0..2, "[ ] ", "[ ] |"),
        // At its start: stays before it.
        ("ab|cd", 2..3, "XYZ", "ab|XYZd"),
        ("ab|cd", 2..2, "XYZ", "ab|XYZcd"),
        // Inside it: goes behind the new text.
        ("abc|def", 1..5, "-", "a-|f"),
        // A selection across the change is stretched or shrunk.
        ("a^bcde|f", 2..4, "", "a^be|f"),
        ("a|bcde^f", 2..4, "12345", "a|b12345e^f"),
    ];
    for (before, range, text, after) in cases {
        let mut editor = note(before);
        assert!(editor.replace(range, text));
        assert_eq!(picture(&editor), after, "{before}");
        press(&mut editor, &[Undo]);
        assert_eq!(picture(&editor), before);
    }
}

#[test]
fn the_selection_is_reported_in_text_order() {
    let forward = note("a^bc|d");
    let backward = note("a|bc^d");
    assert_eq!(forward.selection(), backward.selection());
    assert_eq!(forward.copy(), Some("bc"));
    assert_eq!(backward.copy(), Some("bc"));
    assert!(forward.has_selection());
    let none = note("ab|");
    assert_eq!(none.selection(), 2..2);
    assert!(!none.has_selection());
    assert!(!none.is_empty());
    assert!(note("|").is_empty());
}

#[test]
fn debug_output_shows_sizes_but_never_the_text() {
    let mut editor = note("|");
    press(&mut editor, &[Type("geheim"), Paste(" wachtwoord")]);
    editor.set_composition("hunter2", None);
    let shown = format!("{editor:?}");
    for secret in ["geheim", "wachtwoord", "hunter2"] {
        assert!(!shown.contains(secret), "{shown}");
    }
    assert!(shown.contains("bytes: 24"), "{shown}");
}
