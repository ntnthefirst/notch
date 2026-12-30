//! One note.

use std::fmt;
use std::ops::Range;

use super::checklist::{self, CheckLine};
use crate::edit::{Editor, Mode, cluster, lines};
use crate::strings::{Lang, Text};
use crate::theme::notes::{NOTE_MAX_BYTES, TITLE_MAX_BYTES};

/// Names a note for as long as the app runs. The numbers start anew with
/// every start; what stays the same between starts is the file of a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteId(u64);

impl NoteId {
    pub(super) const fn new(number: u64) -> Self {
        Self(number)
    }

    /// A number that stays with the note while the app runs, for naming
    /// what stands for it on screen.
    pub const fn number(self) -> u64 {
        self.0
    }
}

/// Changes of a note that are not written yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsaved {
    /// When the first of them was made.
    pub since_ms: u64,
    /// When the last of them was made.
    pub latest_ms: u64,
}

pub struct Note {
    pub(super) id: NoteId,
    pub(super) editor: Editor,
    pub(super) pinned: bool,
    pub(super) created_ms: u64,
    pub(super) edited_ms: u64,
    pub(super) unsaved: Option<Unsaved>,
    /// The number in the name of the file that holds this note, once
    /// there is one.
    pub(super) file: Option<u64>,
}

impl Note {
    pub(super) fn new(id: NoteId, now_ms: u64) -> Self {
        Self {
            id,
            editor: Editor::new(Mode::MultiLine).with_max_bytes(NOTE_MAX_BYTES),
            pinned: false,
            created_ms: now_ms,
            edited_ms: now_ms,
            unsaved: None,
            file: None,
        }
    }

    /// Gives a new note its first text, which is then where undo stops.
    pub(super) fn fill(&mut self, now_ms: u64, text: &str) {
        self.editor.paste(text);
        self.editor.forget_history();
        self.touch(now_ms);
    }

    pub const fn id(&self) -> NoteId {
        self.id
    }

    pub fn text(&self) -> &str {
        self.editor.text()
    }

    /// The text with its caret, selection and composition, for drawing.
    pub const fn editor(&self) -> &Editor {
        &self.editor
    }

    /// The title: the first line that says something, without the space
    /// around it and without a checklist box. Empty for a note that holds
    /// nothing.
    pub fn title(&self) -> &str {
        &self.text()[self.title_range()]
    }

    /// Where the title stands in the text.
    pub fn title_range(&self) -> Range<usize> {
        let text = self.text();
        for line in lines::ranges(text) {
            let item = checklist::read(text, line.clone()).map_or(line, |check| check.item);
            let said = text[item.clone()].trim();
            if said.is_empty() {
                continue;
            }
            let start = item.end - text[item].trim_start().len();
            // A first line without end is cut, between two characters.
            let length = cluster::floor(said, TITLE_MAX_BYTES);
            return start..start + length;
        }
        0..0
    }

    /// The title to show, with a stand-in for a note without one.
    pub fn title_in(&self, lang: Lang) -> &str {
        match self.title() {
            "" => Text::NotesUntitled.get(lang),
            title => title,
        }
    }

    /// Whether the note holds nothing but white space.
    pub fn is_blank(&self) -> bool {
        self.text().trim().is_empty()
    }

    pub const fn is_pinned(&self) -> bool {
        self.pinned
    }

    /// When the note was made, in milliseconds since 1970.
    pub const fn created_ms(&self) -> u64 {
        self.created_ms
    }

    /// When its text was last changed.
    pub const fn edited_ms(&self) -> u64 {
        self.edited_ms
    }

    /// The changes that are not written yet, if there are any.
    pub const fn unsaved(&self) -> Option<Unsaved> {
        self.unsaved
    }

    /// The checklist lines, from top to bottom, for drawing their boxes.
    pub fn check_lines(&self) -> Vec<CheckLine> {
        checklist::all(self.text())
    }

    /// Does anything to the text or the caret: every key and click in a
    /// note comes through here. When the text changed, the note counts as
    /// edited at `now_ms` and as not written.
    pub fn edit<R>(&mut self, now_ms: u64, change: impl FnOnce(&mut Editor) -> R) -> R {
        let before = self.editor.revision();
        let result = change(&mut self.editor);
        if self.editor.revision() != before {
            self.edited_ms = now_ms;
            self.touch(now_ms);
        }
        result
    }

    /// Types text. A dash with a space, or two square brackets, at the
    /// start of a line become a checklist box.
    pub fn type_text(&mut self, now_ms: u64, text: &str) -> bool {
        self.edit(now_ms, |editor| {
            let typed = editor.insert(text);
            if typed {
                checklist::shortcut(editor);
            }
            typed
        })
    }

    /// Enter: a new line, the next item of a checklist, or the end of the
    /// list when the item is still empty.
    pub fn press_enter(&mut self, now_ms: u64) -> bool {
        self.edit(now_ms, checklist::enter)
    }

    /// Backspace: at the start of a checklist item the box goes as a
    /// whole, so no half of one is left behind.
    pub fn press_backspace(&mut self, now_ms: u64) -> bool {
        self.edit(now_ms, checklist::backspace)
    }

    /// Ticks or unticks the checklist item on the line that holds the
    /// place `at`. Returns false when that is not a checklist line.
    pub fn toggle_check(&mut self, now_ms: u64, at: usize) -> bool {
        self.edit(now_ms, |editor| checklist::toggle(editor, at))
    }

    /// Pins the note to the top of the list, or lets it go. That is not a
    /// change of its text: the note does not count as edited, but it has
    /// to be written. Returns whether anything changed.
    pub fn set_pinned(&mut self, pinned: bool, now_ms: u64) -> bool {
        if self.pinned == pinned {
            return false;
        }
        self.pinned = pinned;
        self.touch(now_ms);
        true
    }

    fn touch(&mut self, now_ms: u64) {
        let since_ms = self.unsaved.map_or(now_ms, |unsaved| unsaved.since_ms);
        self.unsaved = Some(Unsaved {
            since_ms,
            latest_ms: now_ms,
        });
    }
}

impl fmt::Debug for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never the text, and not the title either: it is text too.
        f.debug_struct("Note")
            .field("id", &self.id)
            .field("bytes", &self.text().len())
            .field("pinned", &self.pinned)
            .field("unsaved", &self.unsaved.is_some())
            .field("on_disk", &self.file.is_some())
            .finish()
    }
}
