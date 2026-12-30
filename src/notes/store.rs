//! Notes on disk: one plain text file for each note.
//!
//! `<data>/notes/` holds the notes and `<data>/notes/trash/` the deleted
//! ones. A file is named after the moment its note was made, and only a
//! file with such a name is ever read as a note, written to or moved.
//!
//! Deleting a note moves its file to the trash and restoring it moves the
//! file back. A move never replaces a file: when the name is taken, the
//! note gets the next number that is free. The one thing that removes a
//! file is [`NoteStore::purge`], and it only reaches into the trash.
//!
//! Every write goes through [`crate::storage`], which replaces a file in
//! one step, so a crash leaves the old note or the new one and never half
//! of either. A file that cannot be read as a note stays where it is and
//! is listed in [`Loaded::skipped`].
//!
//! The functions here do their disk work before they return. Typing does
//! not wait for it because [`Autosave`] says when a write is due, and the
//! caller only calls [`NoteStore::save_due`] then.

mod autosave;
mod format;
mod last;
mod report;
mod stamp;
#[cfg(test)]
mod tests;

use std::io;

pub use autosave::Autosave;
pub use format::Damage;
pub use report::{Loaded, Reason, Skipped};

use super::model::{Note, NoteId, Notes, Stored, Unsaved};
use crate::storage::{DataDir, StorageError};
use crate::theme::notes::FILE_NAME_TRIES;

const NOTES: &str = "notes";
const TRASH: &str = "notes/trash";
const EXTENSION: &str = ".txt";

fn live_name(number: u64) -> String {
    format!("{NOTES}/{number}{EXTENSION}")
}

fn trash_name(number: u64) -> String {
    format!("{TRASH}/{number}{EXTENSION}")
}

/// Reads and writes the notes of one data folder.
#[derive(Clone, Debug)]
pub struct NoteStore {
    data: DataDir,
}

impl NoteStore {
    /// Nothing is read or created yet: a folder appears with the first
    /// note that is written.
    pub const fn new(data: DataDir) -> Self {
        Self { data }
    }

    /// Reads every note and every deleted note. This does not fail as a
    /// whole: what cannot be read is skipped, left on disk as it is, and
    /// listed with the reason.
    pub fn load(&self) -> Loaded {
        let mut skipped = Vec::new();
        let live = self.read_folder(NOTES, &mut skipped);
        let trash = self.read_folder(TRASH, &mut skipped);
        Loaded {
            notes: Notes::from_stored(live, trash),
            skipped,
        }
    }

    /// Writes one note now, if it has changes that are not on disk.
    pub fn save(&self, notes: &mut Notes, id: NoteId, now_ms: u64) -> Result<(), StorageError> {
        match notes.get_mut(id) {
            Some(note) => self.write_note(note, now_ms).map(|_| ()),
            None => Ok(()),
        }
    }

    /// Writes the notes whose changes have waited long enough by `rule`,
    /// and says how many files were written. Call it when the timer set
    /// to [`Autosave::next_ms`] fires.
    pub fn save_due(
        &self,
        notes: &mut Notes,
        rule: Autosave,
        now_ms: u64,
    ) -> Result<usize, StorageError> {
        self.save_where(notes, now_ms, |unsaved| rule.is_due(unsaved, now_ms))
    }

    /// Writes every note that has changes, however new: for when the page
    /// is hidden or the app closes.
    pub fn save_all(&self, notes: &mut Notes, now_ms: u64) -> Result<usize, StorageError> {
        self.save_where(notes, now_ms, |_| true)
    }

    /// Moves a note to the trash, in the folder and in `notes`. Changes
    /// that were not written yet are written first, so the trash holds the
    /// note as it was last seen. When the disk refuses, the note stays in
    /// the list. Returns false when there is no such note.
    pub fn delete(&self, notes: &mut Notes, id: NoteId, now_ms: u64) -> Result<bool, StorageError> {
        let Some(note) = notes.get_mut(id) else {
            return Ok(false);
        };
        self.write_note(note, now_ms)?;
        self.move_file(note, live_name, trash_name)?;
        Ok(notes.delete(id))
    }

    /// Brings a deleted note back, in the folder and in `notes`. Returns
    /// false when no such note is in the trash.
    pub fn restore(&self, notes: &mut Notes, id: NoteId) -> Result<bool, StorageError> {
        let Some(note) = notes.get_deleted_mut(id) else {
            return Ok(false);
        };
        self.move_file(note, trash_name, live_name)?;
        Ok(notes.restore(id))
    }

    /// Removes a deleted note for good, file and all. Nothing else in the
    /// app removes a note, and nothing calls this by itself: it is for
    /// the moment the user says "delete forever". A note that is not in
    /// the trash is left alone, and false comes back.
    pub fn purge(&self, notes: &mut Notes, id: NoteId) -> Result<bool, StorageError> {
        let Some(note) = notes.get_deleted(id) else {
            return Ok(false);
        };
        if let Some(number) = note.file() {
            self.data.remove(&trash_name(number))?;
        }
        Ok(notes.purge(id))
    }

    fn read_folder(&self, folder: &str, skipped: &mut Vec<Skipped>) -> Vec<Stored> {
        let names = match self.data.list(folder) {
            Ok(names) => names,
            Err(error) => {
                skipped.push(Skipped {
                    file: folder.to_owned(),
                    reason: Reason::Unreadable(error),
                });
                return Vec::new();
            }
        };
        let mut notes = Vec::new();
        for name in names {
            let file = format!("{folder}/{name}");
            match self.read_file(&file, &name) {
                Ok(Some(stored)) => notes.push(stored),
                // Gone since the folder was listed.
                Ok(None) => {}
                Err(reason) => skipped.push(Skipped { file, reason }),
            }
        }
        notes
    }

    fn read_file(&self, file: &str, name: &str) -> Result<Option<Stored>, Reason> {
        let number = file_number(name)?;
        let Some(bytes) = self.data.read(file).map_err(Reason::Unreadable)? else {
            return Ok(None);
        };
        let content = format::parse(&bytes).map_err(Reason::Damaged)?;
        Ok(Some(Stored {
            file: number,
            created_ms: content.created_ms,
            edited_ms: content.edited_ms,
            pinned: content.pinned,
            text: content.text,
        }))
    }

    fn save_where(
        &self,
        notes: &mut Notes,
        now_ms: u64,
        due: impl Fn(Unsaved) -> bool,
    ) -> Result<usize, StorageError> {
        let mut written = 0;
        let mut first_error = None;
        for note in notes.live_mut() {
            if !note.unsaved().is_some_and(&due) {
                continue;
            }
            match self.write_note(note, now_ms) {
                Ok(wrote) => written += usize::from(wrote),
                // One note that cannot be written must not keep the
                // others from the disk.
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        first_error.map_or(Ok(written), Err)
    }

    /// Writes a note that has changes, and says whether a file was
    /// written. When that fails the changes stay marked, to be tried
    /// again after a pause.
    fn write_note(&self, note: &mut Note, now_ms: u64) -> Result<bool, StorageError> {
        if note.unsaved().is_none() {
            return Ok(false);
        }
        // A note that never held anything gets no file.
        let worth_a_file = note.file().is_some() || !note.is_blank();
        if worth_a_file {
            if let Err(error) = self.write_file(note) {
                note.postpone(now_ms);
                return Err(error);
            }
        }
        note.mark_saved();
        Ok(worth_a_file)
    }

    fn write_file(&self, note: &mut Note) -> Result<(), StorageError> {
        let bytes = encode(note);
        if let Some(number) = note.file() {
            return self.data.write(&live_name(number), &bytes);
        }
        let number = place(note.created_ms(), live_name, |name| {
            self.data.write_new(name, &bytes)
        })?;
        note.set_file(number);
        Ok(())
    }

    /// Moves the file of a note from one folder to the other, to the
    /// first number that is free there, and tells the note its number. A
    /// note that was never written has no file to move.
    fn move_file(
        &self,
        note: &mut Note,
        from: fn(u64) -> String,
        to: fn(u64) -> String,
    ) -> Result<(), StorageError> {
        let Some(number) = note.file() else {
            return Ok(());
        };
        let source = from(number);
        let moved = place(number, to, |target| self.data.move_new(&source, target));
        let gone = matches!(
            &moved,
            Err(StorageError::Io { name, kind: io::ErrorKind::NotFound }) if *name == source
        );
        let number = if gone {
            // The file went away behind the app's back. The note is
            // still here, so it is written where it should have gone.
            let bytes = encode(note);
            place(number, to, |target| self.data.write_new(target, &bytes))?
        } else {
            moved?
        };
        note.set_file(number);
        Ok(())
    }
}

fn encode(note: &Note) -> Vec<u8> {
    format::encode(
        note.created_ms(),
        note.edited_ms(),
        note.is_pinned(),
        note.text(),
    )
}

/// The number in the name of a note's file. Only a name this module would
/// write itself counts. `007.txt` is somebody else's file: read as note 7
/// it could later be written over the real one.
fn file_number(name: &str) -> Result<u64, Reason> {
    let number = |stem: &str| {
        let number = stem.parse::<u64>().ok()?;
        (number.to_string() == stem).then_some(number)
    };
    if let Some(number) = name.strip_suffix(EXTENSION).and_then(number) {
        return Ok(number);
    }
    let beside_a_note = name
        .split_once(".txt.")
        .is_some_and(|(stem, _)| number(stem).is_some());
    Err(if beside_a_note {
        Reason::Unfinished
    } else {
        Reason::NotANote
    })
}

/// Tries `put` under the name with the number `first`, then the next, and
/// so on until a name is free. Gives back the number that worked.
fn place(
    first: u64,
    name: fn(u64) -> String,
    mut put: impl FnMut(&str) -> Result<bool, StorageError>,
) -> Result<u64, StorageError> {
    let mut tried = String::new();
    for number in (0..FILE_NAME_TRIES).filter_map(|step| first.checked_add(step)) {
        tried = name(number);
        if put(&tried)? {
            return Ok(number);
        }
    }
    Err(StorageError::Io {
        name: tried,
        kind: io::ErrorKind::AlreadyExists,
    })
}
