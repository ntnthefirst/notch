//! Text an input method composes: shown, replaced, committed, cancelled.

use super::Key::{Click, Go, Redo, Type, Undo};
use super::Motion::Left;
use super::*;

#[test]
fn a_composition_is_shown_at_the_caret_and_follows_its_updates() {
    let mut editor = note("ab|cd");
    editor.set_composition("n", None);
    assert_eq!(picture(&editor), "ab{n|}cd");
    assert_eq!(editor.composition(), Some(2..3));
    editor.set_composition("ni", None);
    assert_eq!(picture(&editor), "ab{ni|}cd");
    editor.set_composition("ni", Some(1));
    assert_eq!(picture(&editor), "ab{n|i}cd");
    editor.set_composition("n", Some(0));
    assert_eq!(picture(&editor), "ab{|n}cd");
    editor.set_composition("", None);
    assert_eq!(picture(&editor), "ab{|}cd");
    assert_sound(&editor);
}

#[test]
fn committing_keeps_the_result_as_one_undo_step() {
    let mut editor = note("ab|cd");
    editor.set_composition("n", None);
    editor.set_composition("ni", None);
    editor.set_composition("nih", None);
    assert!(editor.commit_composition(Some("\u{4f60}")));
    assert_eq!(picture(&editor), "ab\u{4f60}|cd");
    assert_eq!(editor.composition(), None);
    press(&mut editor, &[Undo]);
    assert_eq!(picture(&editor), "ab|cd");
    assert!(!editor.can_undo());
    press(&mut editor, &[Redo]);
    assert_eq!(picture(&editor), "ab\u{4f60}|cd");
}

#[test]
fn committing_without_a_result_keeps_what_is_shown() {
    let mut editor = note("ab|cd");
    editor.set_composition("xyz", Some(1));
    assert!(editor.commit_composition(None));
    assert_eq!(picture(&editor), "abxyz|cd");
    press(&mut editor, &[Undo]);
    assert_eq!(picture(&editor), "ab|cd");
}

#[test]
fn cancelling_leaves_no_trace() {
    let mut editor = note("ab|cd");
    let before = editor.revision();
    editor.set_composition("xyz", None);
    assert_ne!(editor.revision(), before);
    assert!(editor.cancel_composition());
    assert_eq!(picture(&editor), "ab|cd");
    assert_eq!(editor.composition(), None);
    assert!(!editor.can_undo());
    assert!(!editor.cancel_composition());
}

#[test]
fn a_composition_takes_the_place_of_a_selection() {
    let mut editor = note("a^bc|d");
    editor.set_composition("x", None);
    assert_eq!(picture(&editor), "a{x|}d");
    // Cancelling brings the selection back as it was.
    editor.cancel_composition();
    assert_eq!(picture(&editor), "a^bc|d");

    editor.set_composition("x", None);
    editor.commit_composition(Some("y"));
    assert_eq!(picture(&editor), "ay|d");
    press(&mut editor, &[Undo]);
    assert_eq!(picture(&editor), "a^bc|d");
    press(&mut editor, &[Redo]);
    assert_eq!(picture(&editor), "ay|d");

    let mut backwards = note("a|bc^d");
    backwards.set_composition("x", None);
    backwards.cancel_composition();
    assert_eq!(picture(&backwards), "a|bc^d");
}

#[test]
fn an_emptied_composition_still_removes_what_it_replaced() {
    let mut editor = note("a^bc|d");
    editor.set_composition("x", None);
    editor.set_composition("", None);
    assert!(editor.commit_composition(None));
    assert_eq!(picture(&editor), "a|d");
    press(&mut editor, &[Undo]);
    assert_eq!(picture(&editor), "a^bc|d");

    // With nothing replaced and nothing kept there is nothing to undo.
    let mut editor = note("ab|");
    editor.set_composition("x", None);
    editor.set_composition("", None);
    editor.commit_composition(None);
    assert_eq!(picture(&editor), "ab|");
    assert!(!editor.can_undo());
}

#[test]
fn updates_are_not_undo_steps() {
    let mut editor = note("|");
    press(&mut editor, &[Type("a")]);
    for shown in ["k", "ka", "kan", "kanj", "kanji"] {
        editor.set_composition(shown, None);
    }
    editor.commit_composition(Some("\u{6f22}\u{5b57}"));
    assert_eq!(picture(&editor), "a\u{6f22}\u{5b57}|");
    press(&mut editor, &[Undo]);
    assert_eq!(picture(&editor), "a|");
    press(&mut editor, &[Undo]);
    assert_eq!(picture(&editor), "|");
}

#[test]
fn any_other_action_first_commits_what_is_shown() {
    let mut editor = note("ab|cd");
    editor.set_composition("ni", None);
    press(&mut editor, &[Go(Left)]);
    assert_eq!(picture(&editor), "abn|icd");

    let mut editor = note("ab|cd");
    editor.set_composition("ni", None);
    press(&mut editor, &[Click(0)]);
    assert_eq!(picture(&editor), "|abnicd");

    let mut editor = note("ab|cd");
    editor.set_composition("ni", Some(0));
    press(&mut editor, &[Type("x")]);
    assert_eq!(picture(&editor), "abnix|cd");

    let mut editor = note("ab|cd");
    editor.set_composition("ni", None);
    press(&mut editor, &[Key::Backspace]);
    assert_eq!(picture(&editor), "abn|cd");

    // Undo then takes the committed text back first.
    let mut editor = note("ab|cd");
    editor.set_composition("ni", None);
    press(&mut editor, &[Undo]);
    assert_eq!(picture(&editor), "ab|cd");
    assert_eq!(editor.composition(), None);
}

#[test]
fn a_result_without_a_composition_is_typed() {
    let mut editor = note("a|b");
    assert!(editor.commit_composition(Some("x")));
    assert_eq!(picture(&editor), "ax|b");
    assert!(!editor.commit_composition(None));
    assert!(!editor.commit_composition(Some("")));
    assert_eq!(picture(&editor), "ax|b");
}

#[test]
fn a_composition_respects_the_limit_and_the_mode() {
    let mut editor = Editor::with_text(Mode::MultiLine, "abc").with_max_bytes(4);
    editor.set_composition("xyz", None);
    assert_eq!(picture(&editor), "abc{x|}");
    editor.set_composition("\u{4f60}", None);
    assert_eq!(picture(&editor), "abc{|}");
    assert!(editor.commit_composition(Some("yz")));
    assert_eq!(picture(&editor), "abcy|");

    let mut line = field(Mode::SingleLine, "a|b");
    line.set_composition("x\ny", None);
    assert_eq!(picture(&line), "a{x y|}b");
    line.commit_composition(Some("p\r\nq"));
    assert_eq!(picture(&line), "ap q|b");
}

#[test]
fn the_caret_of_a_composition_never_splits_a_character() {
    let mut editor = note("|");
    editor.set_composition("e\u{301}x", Some(1));
    assert_eq!(picture(&editor), "{|e\u{301}x}");
    editor.set_composition("e\u{301}x", Some(3));
    assert_eq!(picture(&editor), "{e\u{301}|x}");
    editor.set_composition("e\u{301}x", Some(99));
    assert_eq!(picture(&editor), "{e\u{301}x|}");
    assert_sound(&editor);

    // A composition that ends before a loose accent pushes the caret
    // behind the character the two now form.
    let mut editor = note("|\u{301}");
    editor.set_composition("e", None);
    assert_eq!(editor.caret(), 3);
    assert_sound(&editor);
}
