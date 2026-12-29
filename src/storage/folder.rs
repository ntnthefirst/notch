//! A folder of files that each hold one thing, such as one note.
//!
//! Such a folder needs more than reading and replacing a file by name: its
//! files are listed, created under a name that must be free, moved to
//! another folder and, when the user says so, removed. Creating and moving
//! never replace a file: when the name is taken they do nothing and say so.
//!
//! A name is first taken with an empty file and only then filled or moved
//! onto, so the step that replaces something only ever replaces that empty
//! file of our own. A crash between the two steps leaves the empty file
//! behind and everything else as it was.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::Path;

use super::{DataDir, StorageError, atomic, io_error};

impl DataDir {
    /// The names of the files directly in the subfolder `folder`, sorted.
    /// Folders inside it are left out. A folder that does not exist yet
    /// has no files.
    pub fn list(&self, folder: &str) -> Result<Vec<String>, StorageError> {
        let failed = |error: io::Error| io_error(folder, error.kind());
        let entries = match fs::read_dir(self.path(folder)?) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(failed(error)),
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(failed)?;
            if entry.file_type().map_err(failed)?.is_file() {
                names.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        names.sort();
        Ok(names)
    }

    /// Writes a file that must not exist yet, creating its folder when
    /// that is missing. Returns false, and writes nothing, when the name
    /// is taken.
    pub fn write_new(&self, name: &str, bytes: &[u8]) -> Result<bool, StorageError> {
        let path = self.path(name)?;
        let failed = |error: io::Error| io_error(name, error.kind());
        if !take(&path).map_err(failed)? {
            return Ok(false);
        }
        atomic::write(&path, bytes).map_err(|error| {
            give_back(&path);
            failed(error)
        })?;
        Ok(true)
    }

    /// Moves the file `from` to the name `to`, which must be free, creating
    /// the folder of `to` when that is missing. Returns false, and moves
    /// nothing, when the name is taken.
    pub fn move_new(&self, from: &str, to: &str) -> Result<bool, StorageError> {
        let source = self.path(from)?;
        let target = self.path(to)?;
        if !source.is_file() {
            return Err(io_error(from, io::ErrorKind::NotFound));
        }
        if !take(&target).map_err(|error| io_error(to, error.kind()))? {
            return Ok(false);
        }
        fs::rename(&source, &target).map_err(|error| {
            give_back(&target);
            io_error(from, error.kind())
        })?;
        Ok(true)
    }

    /// Deletes the file `name` for good. Nothing else in this module
    /// deletes a file it did not make itself, and this must only be called
    /// for something the user asked to be rid of. Returns false when there
    /// was no such file.
    pub fn remove(&self, name: &str) -> Result<bool, StorageError> {
        match fs::remove_file(self.path(name)?) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(io_error(name, error.kind())),
        }
    }
}

/// Takes the name `path` with an empty file. Returns false when a file of
/// that name is already there; that file is not opened.
fn take(path: &Path) -> io::Result<bool> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(error),
    }
}

/// Removes the empty file [`take`] made, after the step that should have
/// filled it failed.
fn give_back(path: &Path) {
    let _ = fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::testing::TestDir;

    fn kind_of<T: std::fmt::Debug>(result: Result<T, StorageError>) -> io::ErrorKind {
        match result {
            Err(StorageError::Io { kind, .. }) => kind,
            other => panic!("expected an error from Windows, got {other:?}"),
        }
    }

    #[test]
    fn a_folder_lists_its_files_in_order_and_nothing_else() {
        let dir = TestDir::new("folder-list");
        let data = dir.data_dir();
        assert_eq!(data.list("notes"), Ok(Vec::new()));

        data.write("notes/b.txt", b"b").unwrap();
        data.write("notes/a.txt", b"a").unwrap();
        data.write("notes/trash/c.txt", b"c").unwrap();
        data.write("other.txt", b"o").unwrap();
        // A name the app would never give still shows up.
        fs::write(data.path("notes").unwrap().join("mijn lijstje.txt"), "x").unwrap();

        assert_eq!(
            data.list("notes").unwrap(),
            ["a.txt", "b.txt", "mijn lijstje.txt"]
        );
        assert_eq!(data.list("notes/trash").unwrap(), ["c.txt"]);
        assert!(matches!(
            data.list("../notes"),
            Err(StorageError::BadName(_))
        ));
        // A file is not a folder.
        assert!(data.list("other.txt").is_err());
    }

    #[test]
    fn a_new_file_is_written_only_under_a_free_name() {
        let dir = TestDir::new("folder-new");
        let data = dir.data_dir();
        assert_eq!(data.write_new("notes/1.txt", b"first"), Ok(true));
        assert_eq!(data.write_new("notes/1.txt", b"second"), Ok(false));
        assert_eq!(data.read("notes/1.txt").unwrap().unwrap(), b"first");
        assert_eq!(data.write_new("notes/2.txt", b""), Ok(true));
        assert_eq!(data.read("notes/2.txt").unwrap().unwrap(), b"");
        // Nothing is left beside the files themselves.
        assert_eq!(data.list("notes").unwrap(), ["1.txt", "2.txt"]);
        assert!(matches!(
            data.write_new("notes/../x.txt", b""),
            Err(StorageError::BadName(_))
        ));
    }

    #[test]
    fn a_new_file_that_cannot_be_written_leaves_nothing_behind() {
        let dir = TestDir::new("folder-new-failed");
        let data = dir.data_dir();
        // A file where the folder should be.
        data.write("notes", b"in the way").unwrap();
        assert!(data.write_new("notes/1.txt", b"x").is_err());
        assert_eq!(data.read("notes").unwrap().unwrap(), b"in the way");
        assert_eq!(TestDir::names_in(data.root()), ["notes"]);
    }

    #[test]
    fn a_file_moves_to_a_free_name_in_a_folder_that_may_not_exist_yet() {
        let dir = TestDir::new("folder-move");
        let data = dir.data_dir();
        data.write("notes/1.txt", b"note").unwrap();
        assert_eq!(data.move_new("notes/1.txt", "notes/trash/1.txt"), Ok(true));
        assert_eq!(data.list("notes"), Ok(Vec::new()));
        assert_eq!(data.read("notes/trash/1.txt").unwrap().unwrap(), b"note");
        assert_eq!(data.move_new("notes/trash/1.txt", "notes/7.txt"), Ok(true));
        assert_eq!(data.read("notes/7.txt").unwrap().unwrap(), b"note");
        assert_eq!(data.list("notes/trash"), Ok(Vec::new()));
    }

    #[test]
    fn a_move_never_replaces_a_file() {
        let dir = TestDir::new("folder-move-taken");
        let data = dir.data_dir();
        data.write("notes/1.txt", b"new").unwrap();
        data.write("notes/trash/1.txt", b"earlier").unwrap();
        assert_eq!(data.move_new("notes/1.txt", "notes/trash/1.txt"), Ok(false));
        assert_eq!(data.read("notes/1.txt").unwrap().unwrap(), b"new");
        assert_eq!(data.read("notes/trash/1.txt").unwrap().unwrap(), b"earlier");
        // Not even an empty one, and not itself.
        data.write("notes/trash/2.txt", b"").unwrap();
        assert_eq!(data.move_new("notes/1.txt", "notes/trash/2.txt"), Ok(false));
        assert_eq!(data.move_new("notes/1.txt", "notes/1.txt"), Ok(false));
        assert_eq!(data.read("notes/1.txt").unwrap().unwrap(), b"new");
    }

    #[test]
    fn a_move_of_a_missing_file_fails_and_takes_no_name() {
        let dir = TestDir::new("folder-move-missing");
        let data = dir.data_dir();
        data.write("notes/1.txt", b"note").unwrap();
        let moved = data.move_new("notes/9.txt", "notes/trash/9.txt");
        assert_eq!(kind_of(moved), io::ErrorKind::NotFound);
        assert_eq!(data.list("notes/trash"), Ok(Vec::new()));
        // A folder is not a file that can be moved.
        let moved = data.move_new("notes", "elsewhere");
        assert_eq!(kind_of(moved), io::ErrorKind::NotFound);
        assert_eq!(TestDir::names_in(data.root()), ["notes"]);
    }

    #[test]
    fn remove_deletes_one_file_and_says_when_there_was_none() {
        let dir = TestDir::new("folder-remove");
        let data = dir.data_dir();
        data.write("notes/trash/1.txt", b"old").unwrap();
        data.write("notes/trash/2.txt", b"keep").unwrap();
        assert_eq!(data.remove("notes/trash/1.txt"), Ok(true));
        assert_eq!(data.remove("notes/trash/1.txt"), Ok(false));
        assert_eq!(data.list("notes/trash").unwrap(), ["2.txt"]);
        // A folder is never removed, with or without files in it.
        assert!(data.remove("notes/trash").is_err());
        assert!(data.remove("notes").is_err());
        assert_eq!(data.read("notes/trash/2.txt").unwrap().unwrap(), b"keep");
        assert!(matches!(
            data.remove("../outside.txt"),
            Err(StorageError::BadName(_))
        ));
    }
}
