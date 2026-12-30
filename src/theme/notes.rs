//! Limits and timing of the notes page.

use std::time::Duration;

use super::TextStyle;
use super::clock::SECOND_MS;
use super::typography::BODY;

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

// The page, in DIPs.

/// Width of the zone with the search field and the notes, on the left.
pub const LIST_WIDTH: f32 = 200.0;
/// How wide it may get for large text.
pub const LIST_WIDTH_MAX: f32 = 320.0;
/// The height of a note in that list; larger text makes it higher.
pub const NOTE_ROW: f32 = 30.0;
/// The air above and below the title in a row of larger text.
pub const NOTE_ROW_PAD: f32 = 8.0;
/// What a note is written in: the body size on lines far enough apart to
/// hold a checklist box.
pub const NOTE_TEXT: TextStyle = TextStyle { line: 24.0, ..BODY };
/// The most lines a sentence about something that went wrong runs to.
pub const PROBLEM_LINES: u32 = 2;
/// Width of the line around the note while text is dragged over it.
pub const DROP_LINE: f32 = 2.0;

/// How long closing the app waits for the last notes to be written.
pub const STOP_WAIT: Duration = Duration::from_secs(5);
