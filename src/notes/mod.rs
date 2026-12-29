//! The notes page's logic: what a note is and how it is kept on disk.
//!
//! [`model`] holds the notes in memory and is where typing happens, through
//! the editing model in [`crate::edit`]. [`store`] keeps one plain text
//! file per note in the data folder and decides when to write.
//!
//! A deleted note stays recoverable: its file moves to a trash folder and
//! leaves it only when the user restores the note or asks, in so many
//! words, to delete it for good. What a note says never reaches a log, an
//! error message or `Debug` output.

pub mod model;
pub mod store;
