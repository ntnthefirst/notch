//! Notes in memory: what a note holds and what can be done with it.
//!
//! A note is one text. Its title is not kept apart: it is the first line
//! that says something. The text lives in an [`Editor`], so every note has
//! a caret, a selection and an undo history of its own, and they are still
//! there when the user comes back to it.
//!
//! A deleted note is not gone. It moves to the trash, from where it can be
//! restored, and only [`Notes::purge`] removes it for good.
//!
//! Nothing here touches the disk. Each note remembers whether it has
//! changes that are not written yet, and the store acts on that.

mod checklist;
mod disk;
mod mirror;
mod note;

#[cfg(test)]
mod tests;

use std::cmp::Reverse;

pub use checklist::{CheckLine, all as check_lines};
pub(super) use disk::Stored;
pub use mirror::Stamp;
pub use note::{Note, NoteId, Unsaved};

use crate::strings::Text;

/// All notes, and the deleted ones that can still be restored.
#[derive(Debug, Default)]
pub struct Notes {
    live: Vec<Note>,
    /// Deleted notes, the one deleted last first.
    trash: Vec<Note>,
    last_id: u64,
}

impl Notes {
    /// What the page says while there are no notes.
    pub const EMPTY: Text = Text::NotesEmpty;
    /// What the list of deleted notes says while it is empty.
    pub const TRASH_EMPTY: Text = Text::NotesTrashEmpty;

    /// Starts an empty note. This cannot fail and costs nothing: the note
    /// exists at once and is written only when it holds something.
    pub fn create(&mut self, now_ms: u64) -> NoteId {
        let id = self.next_id();
        self.live.push(Note::new(id, now_ms));
        id
    }

    /// Makes a note of text that was dropped on the page. Line breaks
    /// around the text are left out. Text that holds nothing makes no
    /// note.
    pub fn create_from_text(&mut self, now_ms: u64, text: &str) -> Option<NoteId> {
        let mut note = Note::new(NoteId::new(self.last_id + 1), now_ms);
        note.fill(now_ms, text.trim_matches(['\r', '\n']).trim_end());
        if note.is_blank() {
            return None;
        }
        self.live.push(note);
        Some(self.next_id())
    }

    /// A note that is not deleted.
    pub fn get(&self, id: NoteId) -> Option<&Note> {
        self.live.iter().find(|note| note.id() == id)
    }

    /// A note that is not deleted, to type in. A deleted note cannot be
    /// changed until it is restored.
    pub fn get_mut(&mut self, id: NoteId) -> Option<&mut Note> {
        self.live.iter_mut().find(|note| note.id() == id)
    }

    /// A deleted note.
    pub fn get_deleted(&self, id: NoteId) -> Option<&Note> {
        self.trash.iter().find(|note| note.id() == id)
    }

    /// The notes as the page lists them: pinned ones first, and within
    /// each group the one that was changed last on top.
    pub fn ordered(&self) -> Vec<&Note> {
        let mut notes: Vec<&Note> = self.live.iter().collect();
        notes.sort_by_key(|note| {
            let newest = (note.edited_ms(), note.created_ms(), note.id());
            (!note.is_pinned(), Reverse(newest))
        });
        notes
    }

    /// The notes that are not deleted, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = &Note> {
        self.live.iter()
    }

    /// The deleted notes, the one deleted last first.
    pub fn deleted(&self) -> &[Note] {
        &self.trash
    }

    /// How many notes there are, not counting deleted ones.
    pub fn len(&self) -> usize {
        self.live.len()
    }

    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }

    /// Moves a note to the trash. A note that holds nothing and was never
    /// written has nothing to bring back, and simply goes. Returns false
    /// when there is no such note.
    pub fn delete(&mut self, id: NoteId) -> bool {
        let Some(index) = self.live.iter().position(|note| note.id() == id) else {
            return false;
        };
        let note = self.live.remove(index);
        if !(note.is_blank() && note.file.is_none()) {
            self.trash.insert(0, note);
        }
        true
    }

    /// Brings a deleted note back, as it was. Returns false when no such
    /// note is in the trash.
    pub fn restore(&mut self, id: NoteId) -> bool {
        let Some(index) = self.trash.iter().position(|note| note.id() == id) else {
            return false;
        };
        let note = self.trash.remove(index);
        self.live.push(note);
        true
    }

    /// Removes a deleted note for good. This is the one way a note is
    /// lost, and only the user's own word may lead here. A note that is
    /// not in the trash is left alone.
    pub fn purge(&mut self, id: NoteId) -> bool {
        let before = self.trash.len();
        self.trash.retain(|note| note.id() != id);
        self.trash.len() != before
    }

    fn next_id(&mut self) -> NoteId {
        self.last_id += 1;
        NoteId::new(self.last_id)
    }
}
