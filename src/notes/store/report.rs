//! What reading the notes folder found, and what it had to pass over.

use std::fmt;

use super::format::Damage;
use crate::notes::model::Notes;
use crate::storage::StorageError;
use crate::strings::{Lang, Text};

/// The notes that were read, and the files that were not.
#[derive(Debug)]
pub struct Loaded {
    pub notes: Notes,
    /// Files in the notes folder that are not shown as notes. Every one
    /// of them is still where it was.
    pub skipped: Vec<Skipped>,
}

impl Loaded {
    /// How many of the skipped files are notes the user will miss.
    pub fn unread(&self) -> usize {
        self.skipped
            .iter()
            .filter(|skipped| skipped.reason.is_a_lost_note())
            .count()
    }

    /// A sentence for the page when notes could not be read. Nothing when
    /// no note is missing.
    pub fn warning(&self, lang: Lang) -> Option<String> {
        Self::warning_of(self.unread(), lang)
    }

    /// The sentence for this many files that were not read.
    pub fn warning_of(unread: usize, lang: Lang) -> Option<String> {
        (unread > 0).then(|| {
            format!(
                "{}: {unread}. {}",
                Text::NotesSkipped.get(lang),
                Text::NotesSkippedKept.get(lang)
            )
        })
    }
}

/// A file that was not read as a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    /// Its name in the data folder, such as `notes/trash/12.txt`.
    pub file: String,
    pub reason: Reason,
}

impl fmt::Display for Skipped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.reason {
            // This reason names the file itself.
            Reason::Unreadable(error) => error.fmt(f),
            reason => write!(f, "{}: {reason}", self.file),
        }
    }
}

/// Why a file was not read as a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The name is not one the app gives a note. Somebody else put the
    /// file there, and it is none of the app's business.
    NotANote,
    /// The file stands beside a note under that note's name with
    /// something added: what a write leaves behind when it is cut short.
    /// The note itself is read from its own file.
    Unfinished,
    /// The file has the name of a note but does not hold one.
    Damaged(Damage),
    /// Windows would not let the file be read.
    Unreadable(StorageError),
}

impl Reason {
    /// Whether a note is missing from the list because of this. An empty
    /// file never held a note, and the other two never were one.
    const fn is_a_lost_note(&self) -> bool {
        match self {
            Self::NotANote | Self::Unfinished | Self::Damaged(Damage::Empty) => false,
            Self::Damaged(_) | Self::Unreadable(_) => true,
        }
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotANote => f.write_str("not a note of this app"),
            Self::Unfinished => f.write_str("left behind by a write that was cut short"),
            Self::Damaged(damage) => damage.fmt(f),
            Self::Unreadable(error) => error.fmt(f),
        }
    }
}
