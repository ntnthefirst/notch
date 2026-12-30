//! Keeping a second set of the same notes, so the disk can be written on a
//! thread of its own. That thread has its copy and the store works on
//! that; the notes the user types in only hear how it went.

use super::Notes;
use super::note::{Note, NoteId, Unsaved};
use crate::edit::{Editor, Mode};
use crate::theme::notes::NOTE_MAX_BYTES;

/// Which state of a note was sent to be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    revision: u64,
    unsaved: Option<Unsaved>,
}

impl Note {
    /// The same note with the same text, without its caret and history.
    pub fn snapshot(&self) -> Note {
        Note {
            id: self.id,
            editor: Editor::with_text(Mode::MultiLine, self.text()).with_max_bytes(NOTE_MAX_BYTES),
            pinned: self.pinned,
            created_ms: self.created_ms,
            edited_ms: self.edited_ms,
            unsaved: self.unsaved,
            file: self.file,
        }
    }

    pub fn stamp(&self) -> Stamp {
        Stamp {
            revision: self.editor.revision(),
            unsaved: self.unsaved,
        }
    }
}

impl Notes {
    /// The same notes once more.
    pub fn snapshot(&self) -> Notes {
        Notes {
            live: self.live.iter().map(Note::snapshot).collect(),
            trash: self.trash.iter().map(Note::snapshot).collect(),
            last_id: self.last_id,
        }
    }

    /// Numbers the notes past `after`, so that they can join notes that
    /// were numbered on their own.
    pub fn renumber_after(&mut self, after: u64) {
        for note in self.live.iter_mut().chain(&mut self.trash) {
            note.id = NoteId::new(after + note.id.number());
        }
        self.last_id += after;
    }

    /// Adds the notes of a set that shares no number with this one.
    pub fn adopt(&mut self, other: Notes) {
        self.last_id = self.last_id.max(other.last_id);
        self.live.extend(other.live);
        self.trash.extend(other.trash);
    }

    /// Takes over a note from the other set. The file this set wrote it
    /// to stays: only the set that writes knows it.
    pub fn put(&mut self, mut note: Note) {
        self.last_id = self.last_id.max(note.id.number());
        match self.live.iter_mut().find(|known| known.id == note.id) {
            Some(known) => {
                note.file = known.file.or(note.file);
                *known = note;
            }
            None => self.live.push(note),
        }
    }

    /// The other set wrote the note as it was at `stamp`, into the file
    /// `file`. Changes made since are still to be written.
    pub fn written(&mut self, id: NoteId, stamp: Stamp, file: Option<u64>) {
        if let Some(note) = self.get_mut(id) {
            note.file = file.or(note.file);
            if note.stamp() == stamp {
                note.unsaved = None;
            }
        }
    }

    /// The other set moved the file of a note, deleted or not. Without a
    /// number there is nothing to learn.
    pub fn held_in(&mut self, id: NoteId, file: Option<u64>) {
        let mut notes = self.live.iter_mut().chain(&mut self.trash);
        if let Some(note) = notes.find(|note| note.id == id) {
            note.file = file.or(note.file);
        }
    }

    /// Writing the note failed: it is tried again after a pause.
    pub fn not_written(&mut self, id: NoteId, now_ms: u64) {
        if let Some(note) = self.get_mut(id) {
            note.postpone(now_ms);
        }
    }

    /// The file that holds a note, deleted or not.
    pub fn file_of(&self, id: NoteId) -> Option<u64> {
        let note = self.get(id).or_else(|| self.get_deleted(id))?;
        note.file
    }

    /// The note that is held by the file `file`.
    pub fn in_file(&self, file: u64) -> Option<NoteId> {
        let held = self.live.iter().find(|note| note.file == Some(file));
        held.map(Note::id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_made_while_writing_is_still_to_be_written() {
        let mut notes = Notes::default();
        let id = notes.create(1);
        notes.get_mut(id).unwrap().type_text(2, "a");
        let stamp = notes.get(id).unwrap().stamp();
        notes.get_mut(id).unwrap().type_text(3, "b");
        notes.written(id, stamp, Some(7));
        assert!(notes.get(id).unwrap().unsaved().is_some());
        assert_eq!(notes.in_file(7), Some(id));
        let stamp = notes.get(id).unwrap().stamp();
        notes.written(id, stamp, Some(7));
        assert!(notes.get(id).unwrap().unsaved().is_none());
    }

    #[test]
    fn what_is_put_over_a_note_keeps_its_file() {
        let mut typed = Notes::default();
        let id = typed.create(1);
        typed.get_mut(id).unwrap().type_text(2, "a");
        let mut disk = Notes::default();
        disk.put(typed.get(id).unwrap().snapshot());
        let stamp = disk.get(id).unwrap().stamp();
        disk.written(id, stamp, Some(3));
        disk.put(typed.get(id).unwrap().snapshot());
        assert_eq!(disk.file_of(id), Some(3));
        assert_eq!(disk.snapshot().get(id).unwrap().text(), "a");
    }
}
