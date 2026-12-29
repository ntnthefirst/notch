//! Tests of the editing model as a whole, driven the way a keyboard and a
//! mouse drive it.
//!
//! A field is written as a picture of its text: `|` is the caret and `^`
//! the other end of a selection. A composition stands between `{` and `}`.

use super::*;

mod composing;
mod keys;
mod modes;
mod random;
mod undo;
mod unicode;

/// A keystroke or a click.
#[derive(Clone, Copy, Debug)]
enum Key {
    Type(&'static str),
    Paste(&'static str),
    Enter,
    Backspace,
    Delete,
    /// An arrow key, Home or End, alone or with Ctrl.
    Go(Motion),
    /// The same with Shift held.
    Shift(Motion),
    /// Deleting up to where a motion leads, as Ctrl+Backspace does.
    Erase(Motion),
    All,
    Cut,
    Undo,
    Redo,
    Click(usize),
    ShiftClick(usize),
    DoubleClick(usize),
}

fn press(editor: &mut Editor, keys: &[Key]) {
    for key in keys {
        match *key {
            Key::Type(text) => {
                editor.insert(text);
            }
            Key::Paste(text) => {
                editor.paste(text);
            }
            Key::Enter => {
                editor.break_line();
            }
            Key::Backspace => {
                editor.backspace();
            }
            Key::Delete => {
                editor.delete();
            }
            Key::Go(motion) => editor.move_caret(motion, false),
            Key::Shift(motion) => editor.move_caret(motion, true),
            Key::Erase(motion) => {
                editor.delete_to(motion);
            }
            Key::All => editor.select_all(),
            Key::Cut => {
                editor.cut();
            }
            Key::Undo => {
                editor.undo();
            }
            Key::Redo => {
                editor.redo();
            }
            Key::Click(index) => editor.set_caret(index, false),
            Key::ShiftClick(index) => editor.set_caret(index, true),
            Key::DoubleClick(index) => editor.select_word_at(index),
        }
    }
}

/// Builds a field from a picture of it.
fn field(mode: Mode, picture: &str) -> Editor {
    let mut text = String::new();
    let (mut anchor, mut caret) = (None, None);
    for c in picture.chars() {
        match c {
            '|' => caret = Some(text.len()),
            '^' => anchor = Some(text.len()),
            c => text.push(c),
        }
    }
    let caret = caret.expect("a picture shows where the caret is");
    let mut editor = Editor::with_text(mode, &text);
    editor.set_caret(anchor.unwrap_or(caret), false);
    editor.set_caret(caret, true);
    assert_eq!(editor.text(), text, "the picture is not a valid field");
    editor
}

/// A field of several lines, as a note is.
fn note(picture: &str) -> Editor {
    field(Mode::MultiLine, picture)
}

/// Draws a field as a picture.
fn picture(editor: &Editor) -> String {
    let mut marks = Vec::new();
    if let Some(composition) = editor.composition() {
        marks.push((composition.start, 0, '{'));
        marks.push((composition.end, 3, '}'));
    }
    if editor.has_selection() {
        marks.push((editor.anchor(), 1, '^'));
    }
    marks.push((editor.caret(), 2, '|'));
    marks.sort();
    let mut drawn = String::new();
    let mut from = 0;
    for (at, _, mark) in marks {
        drawn.push_str(&editor.text()[from..at]);
        drawn.push(mark);
        from = at;
    }
    drawn.push_str(&editor.text()[from..]);
    drawn
}

/// Checks a table of fields, what is pressed in them, and what they look
/// like afterwards.
fn check(cases: &[(&str, &[Key], &str)]) {
    for (before, keys, after) in cases {
        let mut editor = note(before);
        press(&mut editor, keys);
        assert_eq!(picture(&editor), *after, "{before:?} with {keys:?}");
        assert_sound(&editor);
    }
}

/// What must hold for a field whatever happened to it.
fn assert_sound(editor: &Editor) {
    let text = editor.text();
    for place in [editor.caret(), editor.anchor()] {
        assert!(
            cluster::is_boundary(text, place),
            "{place} splits a character"
        );
    }
    let selection = editor.selection();
    assert!(selection.start <= selection.end && selection.end <= text.len());
    assert_eq!(editor.has_selection(), !selection.is_empty());
    let starts = editor.line_starts();
    assert_eq!(starts.first(), Some(&0));
    assert!(starts.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(starts.iter().all(|start| text.is_char_boundary(*start)));
    if let Some(composition) = editor.composition() {
        assert!(composition.end <= text.len());
        assert!(text.is_char_boundary(composition.start));
        assert!(text.is_char_boundary(composition.end));
    }
}

#[test]
fn pictures_read_back_as_they_were_drawn() {
    for drawn in ["|", "ab|", "|ab", "a^b|c", "a|b^c", "^één\n|"] {
        assert_eq!(picture(&note(drawn)), drawn);
    }
    let editor = note("a^bc|d");
    assert_eq!((editor.anchor(), editor.caret()), (1, 3));
    assert_eq!(editor.selection(), 1..3);
    let editor = note("a|bc^d");
    assert_eq!((editor.anchor(), editor.caret()), (3, 1));
    assert_eq!(editor.selection(), 1..3);
}
