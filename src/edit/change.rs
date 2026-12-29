//! Everything that changes the text of a field.
//!
//! Each call says whether the text changed, so a caller knows when there is
//! something to save. Cut, copy and paste work on strings handed in and
//! out: putting them on the clipboard is the caller's business.

use std::ops::Range;

use super::history::{Kind, Selection, Step};
use super::{Editor, Mode, Motion, clean, cluster};

impl Editor {
    /// Puts typed text at the caret, in place of the selection if there is
    /// one. Returns whether anything went in: nothing does when the field
    /// is full or the text holds nothing a field takes.
    pub fn insert(&mut self, text: &str) -> bool {
        self.put(text, Kind::Typing)
    }

    /// The same for text from the clipboard or a drop. Undo takes a paste
    /// back in one step, whatever was typed around it.
    pub fn paste(&mut self, text: &str) -> bool {
        self.put(text, Kind::Single)
    }

    /// Starts a new line, as Enter does. A field of one line has none and
    /// says so by returning false, leaving Enter for the caller to use.
    pub fn break_line(&mut self) -> bool {
        match self.mode {
            Mode::MultiLine => self.put("\n", Kind::Single),
            Mode::SingleLine => false,
        }
    }

    /// The selected text, for the clipboard. Nothing when nothing is
    /// selected.
    pub fn copy(&self) -> Option<&str> {
        let range = self.selection();
        (!range.is_empty()).then(|| &self.text[range])
    }

    /// Takes the selected text out and hands it over for the clipboard.
    pub fn cut(&mut self) -> Option<String> {
        self.leave_run();
        let range = self.selection();
        if range.is_empty() {
            return None;
        }
        let cut = self.text[range.clone()].to_owned();
        self.splice(range, String::new(), Kind::Single);
        Some(cut)
    }

    /// Deletes the character before the caret, or the selection. A
    /// character goes as a whole, accents and all, and so does a Windows
    /// line end.
    pub fn backspace(&mut self) -> bool {
        self.delete_to(Motion::Left)
    }

    /// Deletes the character after the caret, or the selection.
    pub fn delete(&mut self) -> bool {
        self.delete_to(Motion::Right)
    }

    /// Deletes from the caret to where `motion` would take it: a word with
    /// [`Motion::WordLeft`], the rest of the line with [`Motion::LineEnd`].
    /// With a selection, deletes the selection instead.
    pub fn delete_to(&mut self, motion: Motion) -> bool {
        self.commit_composition(None);
        let (range, kind) = if self.has_selection() {
            (self.selection(), Kind::Single)
        } else {
            let to = self.target(motion);
            let kind = match motion {
                Motion::Left => Kind::Backspace,
                Motion::Right => Kind::Delete,
                _ => Kind::Single,
            };
            (to.min(self.caret)..to.max(self.caret), kind)
        };
        self.goal_column = None;
        if range.is_empty() {
            return false;
        }
        self.splice(range, String::new(), kind);
        true
    }

    /// Replaces a part of the text wherever the caret is, as a click on a
    /// checkbox does. The caret and the selection keep their place in the
    /// text around the change; an end that stood inside the replaced part
    /// moves behind the new text.
    pub fn replace(&mut self, range: Range<usize>, text: &str) -> bool {
        self.leave_run();
        let start = cluster::floor(&self.text, range.start);
        let end = cluster::ceil(&self.text, range.end.max(start));
        let inserted = clean::insertable(text, self.mode, self.room(end - start));
        if start == end && inserted.is_empty() {
            return false;
        }
        let before = self.selected();
        let removed = self.text[start..end].to_owned();
        self.text.replace_range(start..end, &inserted);
        self.revision += 1;
        let moved = |index: usize| {
            let index = if index <= start {
                index
            } else if index >= end {
                index - (end - start) + inserted.len()
            } else {
                start + inserted.len()
            };
            cluster::ceil(&self.text, index)
        };
        let after = Selection {
            anchor: moved(self.anchor),
            caret: moved(self.caret),
        };
        self.select(after);
        self.history.record(Step {
            at: start,
            removed,
            inserted,
            before,
            after,
            kind: Kind::Single,
        });
        true
    }

    /// Takes back the last change. Typing is taken back a word at a time.
    pub fn undo(&mut self) -> bool {
        self.leave_run();
        let undone = self.history.undo(&mut self.text);
        self.restore(undone)
    }

    /// Brings back what [`Editor::undo`] took away, until something new is
    /// changed.
    pub fn redo(&mut self) -> bool {
        self.leave_run();
        let redone = self.history.redo(&mut self.text);
        self.restore(redone)
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Lets go of everything undo and redo remember, to free its memory or
    /// because the text is now a starting point.
    pub fn forget_history(&mut self) {
        self.history.clear();
    }

    fn restore(&mut self, selection: Option<Selection>) -> bool {
        let Some(selection) = selection else {
            return false;
        };
        self.select(selection);
        self.revision += 1;
        true
    }

    fn put(&mut self, text: &str, kind: Kind) -> bool {
        self.commit_composition(None);
        self.goal_column = None;
        let range = self.selection();
        let inserted = clean::insertable(text, self.mode, self.room(range.len()));
        if inserted.is_empty() {
            return false;
        }
        // A line break ends the run of typing, so undo never takes back
        // more than a line at once.
        let kind = if inserted.contains('\n') {
            Kind::Single
        } else {
            kind
        };
        self.splice(range, inserted, kind);
        true
    }

    /// Replaces `range` by `inserted`, puts the caret behind it and
    /// remembers the change for undo.
    fn splice(&mut self, range: Range<usize>, inserted: String, kind: Kind) {
        let before = self.selected();
        let removed = self.text[range.clone()].to_owned();
        self.text.replace_range(range.clone(), &inserted);
        self.revision += 1;
        // New neighbours can form one character, as a letter typed before
        // a loose accent does. The caret then goes behind that character.
        let caret = cluster::ceil(&self.text, range.start + inserted.len());
        let after = Selection::collapsed(caret);
        self.select(after);
        self.history.record(Step {
            at: range.start,
            removed,
            inserted,
            before,
            after,
            kind,
        });
    }
}
