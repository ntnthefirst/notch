//! Which note was open last, so the next start opens it again. One small
//! file in the data folder holds the number of the file of that note.

use super::NoteStore;
use crate::storage::StorageError;

const NAME: &str = "notes-open";

impl NoteStore {
    /// The number of the file of the note that was open last.
    pub fn last_open(&self) -> Option<u64> {
        let bytes = self.data.read(NAME).ok().flatten()?;
        std::str::from_utf8(&bytes).ok()?.trim().parse().ok()
    }

    /// Keeps the number of the file of the note that is open.
    pub fn keep_open(&self, file: u64) -> Result<(), StorageError> {
        self.data.write(NAME, file.to_string().as_bytes())
    }
}
