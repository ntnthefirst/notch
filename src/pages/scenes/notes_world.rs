//! The notes a scene or a test lends the notes page: the sample ones, and
//! as in the app always a note that is open.

use crate::dev::sample::{State, notes};
use crate::notes::model::{NoteId, Notes};
use crate::pages::NotesModel;
use crate::strings::Lang;

pub struct NotesWorld {
    pub notes: Notes,
    pub open: Option<NoteId>,
    /// What went wrong with reading or writing.
    pub problem: Option<String>,
}

impl NotesWorld {
    /// `None` while the notes are being read.
    pub fn new(lang: Lang, state: State) -> Option<Self> {
        let sample = notes::sample(state, lang)?;
        let problem = sample.warning();
        let now = sample.now_ms();
        let mut notes = sample.loaded.notes;
        let open = sample
            .open
            .filter(|id| notes.get(*id).is_some())
            .unwrap_or_else(|| notes.create(now));
        Some(Self {
            notes,
            open: Some(open),
            problem,
        })
    }

    pub(super) fn lend(&self) -> NotesModel<'_> {
        NotesModel {
            notes: &self.notes,
            open: self.open,
            problem: self.problem.as_deref(),
        }
    }
}
