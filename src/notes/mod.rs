//! The notes page's logic: what a note is and what can be done with it.
//!
//! [`model`] holds the notes in memory and is where typing happens, through
//! the editing model in [`crate::edit`].
//!
//! A deleted note stays recoverable: it moves to a trash and leaves it only
//! when the user restores the note or asks, in so many words, to delete it
//! for good. What a note says never reaches a log, an error message or
//! `Debug` output.

pub mod model;
