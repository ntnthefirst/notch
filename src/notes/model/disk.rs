//! What the store needs from the notes and nobody else does: which file
//! holds each note, and whether that file is up to date.

use std::cmp::Reverse;

use super::Notes;
use super::note::{Note, NoteId, Unsaved};
use crate::edit::{Editor, Mode};
use crate::theme::notes::NOTE_MAX_BYTES;

/// A note as a file holds it.
pub(in crate::notes) struct Stored {
    /// The number in the name of the file.
    pub file: u64,
    pub created_ms: u64,
    pub edited_ms: u64,
    pub pinned: bool,
    pub text: String,
}

impl Notes {
    /// The notes that the files hold.
    pub(in crate::notes) fn from_stored(live: Vec<Stored>, trash: Vec<Stored>) -> Self {
        let mut last_id = 0;
        let mut note = |stored: Stored| {
            last_id += 1;
            Note::stored(NoteId::new(last_id), stored)
        };
        let live: Vec<Note> = live.into_iter().map(&mut note).collect();
        let mut trash: Vec<Note> = trash.into_iter().map(&mut note).collect();
        // The files do not say when a note was deleted; the last one
        // worked on is the likeliest to be wanted back.
        trash.sort_by_key(|note| Reverse((note.edited_ms, note.created_ms)));
        Self {
            live,
            trash,
            last_id,
        }
    }

    /// The notes that are not deleted, to write the changed ones.
    pub(in crate::notes) fn live_mut(&mut self) -> impl Iterator<Item = &mut Note> {
        self.live.iter_mut()
    }

    /// A deleted note, to record where its file went.
    pub(in crate::notes) fn get_deleted_mut(&mut self, id: NoteId) -> Option<&mut Note> {
        self.trash.iter_mut().find(|note| note.id == id)
    }
}

impl Note {
    fn stored(id: NoteId, stored: Stored) -> Self {
        Self {
            id,
            // The text is taken exactly as the file has it, also when it
            // is longer than a note may grow.
            editor: Editor::with_text(Mode::MultiLine, &stored.text).with_max_bytes(NOTE_MAX_BYTES),
            pinned: stored.pinned,
            created_ms: stored.created_ms,
            edited_ms: stored.edited_ms,
            unsaved: None,
            file: Some(stored.file),
        }
    }

    /// The number in the name of the file that holds this note, once it
    /// has been written.
    pub(in crate::notes) const fn file(&self) -> Option<u64> {
        self.file
    }

    pub(in crate::notes) fn set_file(&mut self, number: u64) {
        self.file = Some(number);
    }

    /// Everything is on disk now.
    pub(in crate::notes) fn mark_saved(&mut self) {
        self.unsaved = None;
    }

    /// Writing failed: the changes wait as if they had just been made, so
    /// the next attempt comes after a pause and not at once.
    pub(in crate::notes) fn postpone(&mut self, now_ms: u64) {
        self.unsaved = Some(Unsaved {
            since_ms: now_ms,
            latest_ms: now_ms,
        });
    }
}
