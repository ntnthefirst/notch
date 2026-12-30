//! What the notes page is lent, and what it asks for. The app keeps the
//! notes: the page has no more than what is searched for, where the list
//! is scrolled to, and whether the deleted notes show.

use crate::notes::model::{self, NoteId, Notes};
use crate::pages::TextEdit;
use crate::ui::Tick;

/// Everything the notes page shows.
#[derive(Clone, Copy, Debug)]
pub struct NotesModel<'a> {
    pub notes: &'a Notes,
    /// The note that is open to type in.
    pub open: Option<NoteId>,
    /// Why a note could not be written, read or moved, until that is over.
    pub problem: Option<&'a str>,
}

/// What the notes page asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum NotesEffect {
    /// Start an empty note and open it.
    New,
    Open(NoteId),
    Pin(NoteId, bool),
    /// Move the note to the deleted ones.
    Delete(NoteId),
    Restore(NoteId),
    /// Delete for good, which the user said in so many words.
    Purge(NoteId),
    /// What the user did to the text of the note.
    Edit(NoteId, TextEdit),
    /// Tick or untick the checklist item on the line at this place.
    Tick(NoteId, usize),
}

/// The checklist boxes of a note, for the field to draw.
pub(super) fn ticks(text: &str) -> Vec<Tick> {
    let lines = model::check_lines(text).into_iter();
    let ticks = lines.map(|line| Tick {
        mark: line.mark,
        item: line.item,
        done: line.done,
    });
    ticks.collect()
}
