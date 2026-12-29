//! Undo and redo: what counts as one step, and that every step comes back
//! exactly.

use super::Key::{Backspace, Cut, Delete, Enter, Go, Paste, Redo, Shift, Type, Undo};
use super::Motion::{Left, Right, WordLeft};
use super::*;

/// Types a text one letter at a time, as a keyboard does.
fn type_letters(editor: &mut Editor, text: &str) {
    for c in text.chars() {
        editor.insert(c.encode_utf8(&mut [0; 4]));
    }
}

#[test]
fn typing_is_taken_back_a_word_at_a_time() {
    let mut editor = note("|");
    type_letters(&mut editor, "hoi daar jij");
    let stages = ["hoi daar |", "hoi |", "|"];
    for stage in stages {
        assert!(editor.undo());
        assert_eq!(picture(&editor), stage);
    }
    assert!(!editor.undo());
    for stage in ["hoi |", "hoi daar |", "hoi daar jij|"] {
        assert!(editor.redo());
        assert_eq!(picture(&editor), stage);
    }
    assert!(!editor.redo());
}

#[test]
fn moving_the_caret_ends_a_run_of_typing() {
    check(&[
        (
            "|",
            &[Type("a"), Type("b"), Go(Left), Go(Right), Type("c"), Undo],
            "ab|",
        ),
        (
            "|",
            &[
                Type("a"),
                Type("b"),
                Shift(Left),
                Shift(Right),
                Type("c"),
                Undo,
            ],
            "ab|",
        ),
        // Typing somewhere else is a new step by itself.
        ("|xy", &[Type("a"), Go(Right), Type("b"), Undo], "ax|y"),
        ("|xy", &[Type("a"), Go(Right), Type("b"), Undo, Undo], "|xy"),
    ]);
}

#[test]
fn a_run_of_backspace_or_delete_is_one_step() {
    check(&[
        ("hallo|", &[Backspace, Backspace, Backspace, Undo], "hallo|"),
        ("|hallo", &[Delete, Delete, Undo], "|hallo"),
        // The two kinds do not mix.
        ("ha|llo", &[Backspace, Delete, Undo], "h|llo"),
        ("ha|llo", &[Backspace, Delete, Undo, Undo], "ha|llo"),
        // Typing between them splits the run.
        (
            "abc|",
            &[Backspace, Type("x"), Backspace, Undo, Undo],
            "ab|",
        ),
        ("abc|", &[Backspace, Go(Left), Backspace, Undo], "a|b"),
        ("abc|", &[Backspace, Backspace, Undo, Redo], "a|"),
    ]);
}

#[test]
fn pasting_cutting_and_enter_are_steps_of_their_own() {
    check(&[
        ("|", &[Type("a"), Paste("XYZ"), Type("b"), Undo], "aXYZ|"),
        ("|", &[Type("a"), Paste("XYZ"), Type("b"), Undo, Undo], "a|"),
        (
            "|",
            &[Type("a"), Paste("XYZ"), Type("b"), Undo, Undo, Undo],
            "|",
        ),
        ("|", &[Type("ab"), Enter, Type("cd"), Undo], "ab\n|"),
        ("|", &[Type("ab"), Enter, Type("cd"), Undo, Undo], "ab|"),
        ("|", &[Type("ab"), Enter, Type("cd"), Undo, Undo, Undo], "|"),
        ("a^bc|d", &[Cut, Undo], "a^bc|d"),
        ("a^bc|d", &[Cut, Undo, Redo], "a|d"),
        ("een twee|", &[Key::Erase(WordLeft), Undo], "een twee|"),
    ]);
}

#[test]
fn a_replaced_selection_comes_back_selected() {
    check(&[
        ("a^bc|d", &[Type("X"), Undo], "a^bc|d"),
        ("a|bc^d", &[Type("X"), Undo], "a|bc^d"),
        ("a^bc|d", &[Type("X"), Type("Y"), Undo], "a^bc|d"),
        ("a^bc|d", &[Type("X"), Undo, Redo], "aX|d"),
        ("a^bc|d", &[Backspace, Undo], "a^bc|d"),
        ("a^bc|d", &[Paste("12"), Undo], "a^bc|d"),
        ("a^bc|d", &[Enter, Undo], "a^bc|d"),
    ]);
}

#[test]
fn a_new_change_after_undo_closes_the_way_back() {
    let mut editor = note("|");
    press(
        &mut editor,
        &[Type("a"), Go(Left), Go(Right), Type("b"), Undo],
    );
    assert!(editor.can_redo());
    press(&mut editor, &[Type("c")]);
    assert!(!editor.can_redo());
    assert!(!editor.redo());
    assert_eq!(picture(&editor), "ac|");
    press(&mut editor, &[Undo, Undo]);
    assert_eq!(picture(&editor), "|");
    assert!(!editor.can_undo());
}

#[test]
fn a_change_away_from_the_caret_is_undone_with_the_caret_in_place() {
    let mut editor = note("ab|cd");
    assert!(editor.replace(0..1, "XY"));
    assert_eq!(picture(&editor), "XYb|cd");
    assert!(editor.replace(4..5, ""));
    assert_eq!(picture(&editor), "XYb|c");
    press(&mut editor, &[Undo]);
    assert_eq!(picture(&editor), "XYb|cd");
    press(&mut editor, &[Undo]);
    assert_eq!(picture(&editor), "ab|cd");
    press(&mut editor, &[Redo, Redo]);
    assert_eq!(picture(&editor), "XYb|c");
}

#[test]
fn new_text_and_forgetting_clear_the_history() {
    let mut editor = note("|");
    press(&mut editor, &[Type("a"), Paste("b")]);
    editor.set_text("iets anders");
    assert!(!editor.can_undo() && !editor.can_redo());
    assert_eq!(picture(&editor), "iets anders|");

    press(&mut editor, &[Type("!"), Undo]);
    assert!(editor.can_redo());
    press(&mut editor, &[Redo]);
    editor.forget_history();
    assert!(!editor.can_undo() && !editor.can_redo());
    assert!(!editor.undo());
    assert_eq!(picture(&editor), "iets anders!|");
}

#[test]
fn only_changes_of_the_text_change_the_revision() {
    let mut editor = note("ab|cd");
    let start = editor.revision();
    press(
        &mut editor,
        &[Go(Left), Shift(Right), Key::All, Key::Click(1)],
    );
    assert!(!editor.undo());
    assert_eq!(editor.revision(), start);

    let mut seen = vec![start];
    for key in [Type("x"), Backspace, Undo, Redo, Paste("y"), Enter, Cut] {
        press(&mut editor, &[Shift(Left), key]);
        assert!(!seen.contains(&editor.revision()), "{key:?}");
        seen.push(editor.revision());
    }
}

#[test]
fn a_long_session_unwinds_to_the_start_and_back() {
    let mut editor = note("Boodschappen\n|");
    let script = [
        Type("m"),
        Type("e"),
        Type("l"),
        Type("k"),
        Enter,
        Type("b"),
        Type("r"),
        Type("o"),
        Type("o"),
        Type("d"),
        Shift(WordLeft),
        Type("kaas"),
        Enter,
        Paste("e\u{301}e\u{301}n \u{1f1e7}\u{1f1ea}\r\nklaar"),
        Backspace,
        Backspace,
        Go(Left),
        Delete,
        Key::All,
        Cut,
        Undo,
        Go(Left),
        Type("!"),
    ];
    let mut stages = vec![picture(&editor)];
    for key in script {
        let before = editor.revision();
        press(&mut editor, &[key]);
        assert_sound(&editor);
        if editor.revision() != before && !matches!(key, Undo) {
            stages.push(editor.text().to_owned());
        }
    }
    let last = editor.text().to_owned();
    let mut undone = 0;
    while editor.undo() {
        assert_sound(&editor);
        undone += 1;
    }
    assert_eq!(picture(&editor), "Boodschappen\n|");
    assert!(undone > 5 && undone < script.len());
    while editor.redo() {
        assert_sound(&editor);
    }
    assert_eq!(editor.text(), last);
    assert!(stages.len() > undone);
}
