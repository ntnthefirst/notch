//! Checklist lines in a note.
//!
//! A line that starts with `[ ]` is an open item and one that starts with
//! `[x]` a done one. Spaces or tabs may stand before the box, so a list can
//! be indented. That is all there is to it: the file on disk holds exactly
//! this text, and it reads as a checklist in any editor.

use std::ops::Range;

use crate::edit::{Editor, lines};

const OPEN: &str = "[ ]";
const DONE: &str = "[x]";

/// One checklist line, as places in the text of its note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckLine {
    /// The whole line, without its line break.
    pub line: Range<usize>,
    /// The box: `[ ]` or `[x]`. A renderer draws a checkbox in its place.
    pub mark: Range<usize>,
    /// What is to be done: the text behind the box.
    pub item: Range<usize>,
    pub done: bool,
}

/// Reads the line `line` of `text` as a checklist line.
pub(super) fn read(text: &str, line: Range<usize>) -> Option<CheckLine> {
    let content = &text[line.clone()];
    let rest = content.trim_start_matches([' ', '\t']);
    let done = if rest.starts_with(OPEN) {
        false
    } else if rest.starts_with(DONE) || rest.starts_with("[X]") {
        true
    } else {
        return None;
    };
    let start = line.end - rest.len();
    let mark = start..start + OPEN.len();
    // One space sets the item apart from its box.
    let gap = usize::from(text[mark.end..line.end].starts_with(' '));
    Some(CheckLine {
        item: mark.end + gap..line.end,
        line,
        mark,
        done,
    })
}

/// Every checklist line of a text, from top to bottom.
pub fn all(text: &str) -> Vec<CheckLine> {
    lines::ranges(text)
        .filter_map(|line| read(text, line))
        .collect()
}

/// Ticks or unticks the item on the line that holds the place `at`.
/// Returns false when that is not a checklist line.
pub(super) fn toggle(editor: &mut Editor, at: usize) -> bool {
    let text = editor.text();
    let Some(check) = read(text, lines::containing(text, at)) else {
        return false;
    };
    let inside = check.mark.start + 1..check.mark.end - 1;
    editor.replace(inside, if check.done { " " } else { "x" })
}

/// Turns what was just typed at the start of a line into a box: a dash
/// with a space, or two square brackets. Undo brings back what was typed.
pub(super) fn shortcut(editor: &mut Editor) -> bool {
    if editor.has_selection() {
        return false;
    }
    let caret = editor.caret();
    let line = lines::containing(editor.text(), caret);
    let typed = editor.text()[line.start..caret].trim_start_matches([' ', '\t']);
    let start = caret - typed.len();
    match typed {
        "- " => editor.replace(start..caret, "[ ] "),
        "[]" => editor.replace(start..caret, OPEN),
        _ => false,
    }
}

/// What Backspace does: right behind a box it takes the box, anywhere
/// else one character.
pub(super) fn backspace(editor: &mut Editor) -> bool {
    let (text, caret) = (editor.text(), editor.caret());
    let check = read(text, lines::containing(text, caret))
        .filter(|check| !editor.has_selection() && caret == check.item.start);
    match check {
        Some(check) => editor.replace(check.mark.start..caret, ""),
        None => editor.backspace(),
    }
}

/// What Enter does: on a checklist item it starts the next one, on an
/// item that is still empty it ends the list, and anywhere else it starts
/// a plain new line.
pub(super) fn enter(editor: &mut Editor) -> bool {
    let (text, caret) = (editor.text(), editor.caret());
    let check = read(text, lines::containing(text, caret))
        .filter(|check| !editor.has_selection() && caret >= check.item.start);
    let Some(check) = check else {
        return editor.break_line();
    };
    if text[check.item.clone()].trim().is_empty() {
        return editor.replace(check.mark.start..check.line.end, "");
    }
    let next = format!("\n{}{OPEN} ", &text[check.line.start..check.mark.start]);
    editor.paste(&next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_line(line: &str) -> Option<(Range<usize>, Range<usize>, bool)> {
        read(line, 0..line.len()).map(|check| (check.mark, check.item, check.done))
    }

    #[test]
    fn a_line_that_starts_with_a_box_is_a_checklist_line() {
        assert_eq!(read_line("[ ] melk"), Some((0..3, 4..8, false)));
        assert_eq!(read_line("[x] melk"), Some((0..3, 4..8, true)));
        assert_eq!(read_line("[X] melk"), Some((0..3, 4..8, true)));
        assert_eq!(read_line("[ ]"), Some((0..3, 3..3, false)));
        assert_eq!(read_line("[ ] "), Some((0..3, 4..4, false)));
        // Without a space the item starts right behind the box, and only
        // one space is the gap.
        assert_eq!(read_line("[ ]melk"), Some((0..3, 3..7, false)));
        assert_eq!(read_line("[x]  melk"), Some((0..3, 4..9, true)));
    }

    #[test]
    fn a_box_may_be_indented() {
        assert_eq!(read_line("  [ ] melk"), Some((2..5, 6..10, false)));
        assert_eq!(read_line("\t[x] a"), Some((1..4, 5..6, true)));
    }

    #[test]
    fn other_lines_are_not_checklist_lines() {
        for line in [
            "",
            "melk",
            "- melk",
            "[] melk",
            "[  ] melk",
            "[y] melk",
            "[ x] melk",
            "melk [ ]",
            "a [x] b",
            "[",
            "[ ",
            "\u{e9}[ ] melk",
        ] {
            assert_eq!(read_line(line), None, "{line:?}");
        }
    }

    #[test]
    fn backspace_behind_a_box_takes_the_whole_box() {
        let mut editor = Editor::with_text(crate::edit::Mode::MultiLine, "a\n[x] ");
        assert!(backspace(&mut editor));
        assert_eq!(editor.text(), "a\n");
        assert!(backspace(&mut editor));
        assert_eq!(editor.text(), "a");
    }

    #[test]
    fn every_checklist_line_of_a_text_is_found_where_it_stands() {
        let text = "Boodschappen\r\n[ ] melk\n\n  [x] brood\nklaar";
        let found = all(text);
        assert_eq!(found.len(), 2);
        assert_eq!(&text[found[0].line.clone()], "[ ] melk");
        assert_eq!(&text[found[0].mark.clone()], "[ ]");
        assert_eq!(&text[found[0].item.clone()], "melk");
        assert!(!found[0].done);
        assert_eq!(&text[found[1].line.clone()], "  [x] brood");
        assert_eq!(&text[found[1].mark.clone()], "[x]");
        assert_eq!(&text[found[1].item.clone()], "brood");
        assert!(found[1].done);
        assert_eq!(all("geen lijst"), Vec::new());
    }
}
