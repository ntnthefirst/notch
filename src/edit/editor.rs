//! The state of one text field and what a renderer may ask about it.

use std::fmt;
use std::ops::Range;

use super::compose::Composition;
use super::history::{History, Selection};
use super::{Mode, clean, cluster, lines, word};

/// A text with a caret, a selection, an undo history and, while an input
/// method is at work, a composition.
pub struct Editor {
    pub(super) text: String,
    /// Where the selection began. Equal to `caret` when nothing is
    /// selected.
    pub(super) anchor: usize,
    pub(super) caret: usize,
    pub(super) mode: Mode,
    pub(super) max_bytes: usize,
    /// The column Up and Down aim for, kept while the caret only moves
    /// vertically, so it returns to its column after crossing a short line.
    pub(super) goal_column: Option<usize>,
    pub(super) composition: Option<Composition>,
    pub(super) history: History,
    pub(super) revision: u64,
}

impl Editor {
    /// An empty field without a limit on its length.
    pub fn new(mode: Mode) -> Self {
        Self {
            text: String::new(),
            anchor: 0,
            caret: 0,
            mode,
            max_bytes: usize::MAX,
            goal_column: None,
            composition: None,
            history: History::default(),
            revision: 0,
        }
    }

    /// A field that holds `text`, with the caret at its end.
    pub fn with_text(mode: Mode, text: &str) -> Self {
        let mut editor = Self::new(mode);
        editor.set_text(text);
        editor
    }

    /// Limits the text to `max_bytes` bytes of UTF-8. The limit only stops
    /// growth: text that is already longer stays, and typing into a full
    /// field does nothing. What is inserted is cut between two characters.
    #[must_use]
    pub fn with_max_bytes(mut self, max_bytes: usize) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    /// Replaces everything, as when another note is opened. The caret goes
    /// to the end and the undo history starts anew.
    ///
    /// A field of several lines keeps the text exactly as given. A field
    /// of one line shows line breaks and tabs as spaces.
    pub fn set_text(&mut self, text: &str) {
        self.text = match self.mode {
            Mode::MultiLine => text.to_owned(),
            Mode::SingleLine => clean::single_line(text),
        };
        self.anchor = self.text.len();
        self.caret = self.text.len();
        self.goal_column = None;
        self.composition = None;
        self.history.clear();
        self.revision += 1;
    }

    /// The text itself, for something that is not to be kept here.
    pub fn into_text(self) -> String {
        self.text
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub const fn mode(&self) -> Mode {
        self.mode
    }

    pub const fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    /// Where the caret stands.
    pub const fn caret(&self) -> usize {
        self.caret
    }

    /// The end of the selection that stays put while the caret moves.
    pub const fn anchor(&self) -> usize {
        self.anchor
    }

    /// The selected part of the text; empty, at the caret, when nothing is
    /// selected.
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    pub const fn has_selection(&self) -> bool {
        self.anchor != self.caret
    }

    /// The part of the text an input method is still composing, for the
    /// renderer to underline.
    pub fn composition(&self) -> Option<Range<usize>> {
        self.composition.as_ref().map(Composition::range)
    }

    /// Where each line starts. There is always a first line, at zero.
    pub fn line_starts(&self) -> Vec<usize> {
        lines::ranges(&self.text).map(|line| line.start).collect()
    }

    /// A number that changes whenever the text does, so a caller can tell
    /// an edit from a caret movement and a renderer knows when to lay the
    /// text out again.
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Puts the caret at `index`, as a click does. With `extend` the
    /// selection stretches from where it began to there, as a click with
    /// Shift or a drag does. A place inside a character moves to its start.
    pub fn set_caret(&mut self, index: usize, extend: bool) {
        self.leave_run();
        self.caret = cluster::floor(&self.text, index);
        if !extend {
            self.anchor = self.caret;
        }
    }

    pub fn select_all(&mut self) {
        self.leave_run();
        self.anchor = 0;
        self.caret = self.text.len();
    }

    /// Selects the word at `index`, as a double click does: the word that
    /// touches the place, or else the blank space or the single symbol
    /// there.
    pub fn select_word_at(&mut self, index: usize) {
        self.leave_run();
        let found = word::around(&self.text, index);
        self.anchor = found.start;
        self.caret = found.end;
    }

    /// What every action other than typing does first: a composition is
    /// settled as it stands, the run of typing that undo sees as one step
    /// ends, and Up and Down forget their column.
    pub(super) fn leave_run(&mut self) {
        self.commit_composition(None);
        self.history.seal();
        self.goal_column = None;
    }

    pub(super) const fn selected(&self) -> Selection {
        Selection {
            anchor: self.anchor,
            caret: self.caret,
        }
    }

    pub(super) fn select(&mut self, selection: Selection) {
        self.anchor = selection.anchor;
        self.caret = selection.caret;
    }

    /// How many bytes may still come in when `replaced` bytes go out.
    pub(super) fn room(&self, replaced: usize) -> usize {
        self.max_bytes
            .saturating_sub(self.text.len().saturating_sub(replaced))
    }
}

impl fmt::Debug for Editor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Sizes and places only: the text itself is private.
        f.debug_struct("Editor")
            .field("mode", &self.mode)
            .field("bytes", &self.text.len())
            .field("anchor", &self.anchor)
            .field("caret", &self.caret)
            .field("composing", &self.composition.is_some())
            .finish()
    }
}
