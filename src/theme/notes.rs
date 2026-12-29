//! Limits and timing of the notes page.

use super::clock::SECOND_MS;

/// Bytes of text one note may hold. Far more than anyone types, and small
/// enough that a pasted log file cannot make the page slow.
pub const NOTE_MAX_BYTES: usize = 1024 * 1024;

/// Bytes of a note's first line that serve as its title. The list shows
/// less than this; the limit only keeps one endless line from being laid
/// out for every row.
pub const TITLE_MAX_BYTES: usize = 120;

/// How long the typing must have paused before a changed note is written.
pub const AUTOSAVE_QUIET_MS: u64 = 800;

/// How long a changed note waits at most, for when the typing never
/// pauses. A crash then costs no more than this.
pub const AUTOSAVE_MAX_WAIT_MS: u64 = 5 * SECOND_MS;

/// Bytes of a note that a search looks through. Notes are found by what
/// they start with, and a keystroke in the search field must stay cheap.
pub const SEARCH_WINDOW_BYTES: usize = 64 * 1024;

/// How many file names are tried for a note before giving up. A name is
/// only taken when two notes were made in the same millisecond, or when a
/// note is deleted while the trash holds one with the same number.
pub const FILE_NAME_TRIES: u64 = 64;
