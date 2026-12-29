//! Limits and timing of the notes page.

/// Bytes of text one note may hold. Far more than anyone types, and small
/// enough that a pasted log file cannot make the page slow.
pub const NOTE_MAX_BYTES: usize = 1024 * 1024;

/// Bytes of a note's first line that serve as its title. The list shows
/// less than this; the limit only keeps one endless line from being laid
/// out for every row.
pub const TITLE_MAX_BYTES: usize = 120;
