//! Files in the app's data folder.
//!
//! Writing replaces a file in one step, so a crash or a power cut leaves
//! either the old content or the new, never half of each. Reading never
//! panics: a file that is missing, unreadable or damaged becomes a value the
//! caller can act on. A damaged file is copied aside before anything else
//! happens, so what the user had typed into it is not lost.
//!
//! Apart from replacing the file it is asked to write, and removing the one
//! it is asked to remove, this module never deletes or overwrites a file it
//! did not create. Temporary files and copies of damaged files only take
//! names that are free, and the only other thing ever removed is its own
//! unfinished output.

mod atomic;
mod fingerprint;
mod folder;
mod name;
#[cfg(test)]
pub(crate) mod testing;

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub use fingerprint::fingerprint;

/// Largest file that is read. Nothing the app keeps comes near; a larger
/// file is not ours or is broken, and must not be pulled into memory.
pub const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// How many damaged copies of one file are kept side by side. Past that a
/// damaged file is still replaced by defaults, but no longer copied.
pub const MAX_BAD_COPIES: u32 = 32;

/// Why a file could not be read or written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StorageError {
    /// The name is not a plain file name inside the data folder.
    BadName(String),
    /// The file is larger than [`MAX_FILE_BYTES`].
    TooLarge(String),
    /// Windows refused. Holds the file name and what went wrong.
    Io { name: String, kind: io::ErrorKind },
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName(name) => write!(f, "\"{name}\" is not a file name the app can use"),
            Self::TooLarge(name) => write!(f, "{name} is too large to read"),
            Self::Io { name, kind } => write!(f, "{name}: {kind}"),
        }
    }
}

impl std::error::Error for StorageError {}

/// Something the caller should know about a file that was loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// The file could not be understood. `kept_as` names the copy that was
    /// set aside, unless even copying failed.
    Damaged { kept_as: Option<String> },
    /// The file is there but could not be read.
    Unreadable(StorageError),
}

/// What [`DataDir::load`] gives back: the content, or the defaults together
/// with a note on why the file was not used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded<T> {
    pub value: T,
    pub note: Option<Note>,
}

/// The folder an instance keeps its data in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataDir {
    root: PathBuf,
}

impl DataDir {
    /// The folder does not have to exist yet; the first write creates it.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Where the file `name` lives. Names are plain, such as
    /// `settings.json`, with `/` for a subfolder: `notes/today.json`.
    /// Anything that could point outside the data folder is refused.
    pub fn path(&self, name: &str) -> Result<PathBuf, StorageError> {
        match name::relative_path(name) {
            Some(relative) => Ok(self.root.join(relative)),
            None => Err(StorageError::BadName(name.to_owned())),
        }
    }

    /// The content of `name`, or nothing when there is no such file.
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, StorageError> {
        read_limited(&self.path(name)?, MAX_FILE_BYTES).map_err(|problem| match problem {
            ReadProblem::TooLarge => StorageError::TooLarge(name.to_owned()),
            ReadProblem::Io(kind) => io_error(name, kind),
        })
    }

    /// Replaces the content of `name` in one step, creating the file and
    /// its folder when they are missing.
    pub fn write(&self, name: &str, bytes: &[u8]) -> Result<(), StorageError> {
        let path = self.path(name)?;
        let failed = |error: io::Error| io_error(name, error.kind());
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
        }
        atomic::write(&path, bytes).map_err(failed)
    }

    /// Reads `name` and lets `parse` make sense of it. A missing file gives
    /// the defaults without a note. A file that cannot be read, or that
    /// `parse` turns down, gives the defaults with a note; in the second
    /// case the file is first copied to `<name>.bad-<n>`.
    pub fn load<T: Default>(
        &self,
        name: &str,
        parse: impl FnOnce(&[u8]) -> Option<T>,
    ) -> Loaded<T> {
        let (value, note) = match self.read(name) {
            Ok(None) => (None, None),
            Err(error) => (None, Some(Note::Unreadable(error))),
            Ok(Some(bytes)) => match parse(&bytes) {
                Some(value) => (Some(value), None),
                None => {
                    let kept_as = self.keep_bad_copy(name, &bytes);
                    (None, Some(Note::Damaged { kept_as }))
                }
            },
        };
        Loaded {
            value: value.unwrap_or_default(),
            note,
        }
    }

    /// Copies damaged content to the first free `<name>.bad-<n>` and gives
    /// back that name. An existing copy is never written to; one that
    /// already holds this very content is reused, so the same damage is not
    /// copied again on every start.
    fn keep_bad_copy(&self, name: &str, bytes: &[u8]) -> Option<String> {
        for number in 1..=MAX_BAD_COPIES {
            let copy = format!("{name}.bad-{number}");
            let path = self.path(&copy).ok()?;
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let written = file.write_all(bytes).and_then(|()| file.sync_all());
                    drop(file);
                    if written.is_err() {
                        // Half a copy helps nobody, and this one is ours.
                        let _ = fs::remove_file(&path);
                        return None;
                    }
                    return Some(copy);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    if holds(&path, bytes) {
                        return Some(copy);
                    }
                }
                Err(_) => return None,
            }
        }
        None
    }
}

fn io_error(name: &str, kind: io::ErrorKind) -> StorageError {
    StorageError::Io {
        name: name.to_owned(),
        kind,
    }
}

/// Replaces a file outside the data folder in one step, the way
/// [`DataDir::write`] does inside it. For the settings file of another
/// program that the user has linked: the caller has made its backup first.
pub fn replace_file(target: &Path, bytes: &[u8]) -> io::Result<()> {
    atomic::write(target, bytes)
}

/// Whether the file at `path` has exactly this content.
fn holds(path: &Path, bytes: &[u8]) -> bool {
    let same_size = fs::metadata(path).is_ok_and(|file| file.len() == bytes.len() as u64);
    same_size && fs::read(path).is_ok_and(|content| content == bytes)
}

/// Why [`read_limited`] did not hand over a file that is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadProblem {
    TooLarge,
    Io(io::ErrorKind),
}

/// The bytes of a file anywhere on this PC, or nothing when there is no
/// such file. A file of more than `limit` bytes is never pulled into
/// memory, also not when it grows while it is read.
pub fn read_limited(path: &Path, limit: u64) -> Result<Option<Vec<u8>>, ReadProblem> {
    let failed = |error: io::Error| ReadProblem::Io(error.kind());
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed(error)),
    };
    if file.metadata().map_err(failed)?.len() > limit {
        return Err(ReadProblem::TooLarge);
    }
    // The file may grow between the check and the read. Reading one byte
    // past the limit, and no more, catches that.
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > limit {
        return Err(ReadProblem::TooLarge);
    }
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests;
