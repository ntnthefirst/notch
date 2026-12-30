//! Notes: a few on an ordinary day, one of them a checklist that is
//! partly done, and twelve with long titles when there are many.

mod written;

use super::{Content, Moment, State};
use crate::notes::model::{NoteId, Notes};
use crate::notes::store::{Damage, Loaded, Reason, Skipped};
use crate::strings::Lang;

/// Notes are read when the app starts: there is nothing to wait for.
pub const STATES: &[State] = &[State::Full, State::Empty, State::Failing, State::Busy];

/// How many notes there are when there are many.
pub const BUSY_NOTES: usize = 12;

/// The format number of a file that a later version of the app wrote.
const LATER_FORMAT: u32 = 3;
/// How long ago the files that cannot be read were made, in minutes.
const DAMAGED_AGO: [u64; 2] = [2_900, 11_500];

pub struct Sample {
    /// The notes, and the files that were not read as notes.
    pub loaded: Loaded,
    /// The note that is open, when one is.
    pub open: Option<NoteId>,
    lang: Lang,
}

impl Sample {
    pub fn notes(&self) -> &Notes {
        &self.loaded.notes
    }

    /// The sentence above the notes when some could not be read.
    pub fn warning(&self) -> Option<String> {
        self.loaded.warning(self.lang)
    }

    pub fn now_ms(&self) -> u64 {
        Moment::unix_ms()
    }
}

impl Content for Sample {
    fn texts(&self) -> Vec<String> {
        let notes = self.notes();
        let kept = notes.iter().chain(notes.deleted());
        let mut texts: Vec<String> = kept.map(|note| note.text().to_owned()).collect();
        texts.extend(self.loaded.skipped.iter().map(|file| file.file.clone()));
        texts.extend(self.warning());
        texts
    }
}

pub fn sample(state: State, lang: Lang) -> Option<Sample> {
    let mut sample = Sample {
        loaded: Loaded {
            notes: Notes::default(),
            skipped: Vec::new(),
        },
        open: None,
        lang,
    };
    let count = match state {
        State::Full | State::Failing => written::ORDINARY,
        State::Busy => BUSY_NOTES,
        State::Empty => return Some(sample),
        State::Waiting => return None,
    };
    let notes = &mut sample.loaded.notes;
    for note in written::NOTES.iter().take(count) {
        let made = Moment::minutes_ago(note.made_ago);
        let id = notes.create_from_text(made, note.text.get(lang))?;
        let written = notes.get_mut(id)?;
        if note.pinned {
            written.set_pinned(true, made);
        }
        if note.open {
            sample.open = Some(id);
        }
    }
    // One note was thrown away and can still be brought back.
    let thrown = written::THROWN_AWAY.get(lang);
    let id = notes.create_from_text(Moment::minutes_ago(written::THROWN_AGO), thrown)?;
    notes.delete(id);
    if state == State::Failing {
        sample.loaded.skipped = damaged();
    }
    Some(sample)
}

/// Two files in the folder of the notes that are not read: one that is
/// not text, and one from a later version of the app.
fn damaged() -> Vec<Skipped> {
    let reasons = [Damage::NotText, Damage::Newer(LATER_FORMAT)];
    let files = DAMAGED_AGO.iter().zip(reasons);
    files
        .map(|(ago, damage)| Skipped {
            file: format!("notes/{}.txt", Moment::minutes_ago(*ago)),
            reason: Reason::Damaged(damage),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ordinary_day_has_a_pinned_checklist_that_is_partly_done() {
        for lang in Lang::ALL {
            let sample = sample(State::Full, lang).unwrap();
            let notes = sample.notes();
            assert_eq!(notes.len(), written::ORDINARY);
            let first = notes.ordered()[0];
            assert!(first.is_pinned());
            let lines = first.check_lines();
            assert!(lines.len() >= 4);
            let done = lines.iter().filter(|line| line.done).count();
            assert!(done > 0 && done < lines.len());
            assert_eq!(notes.deleted().len(), 1);
            let open = sample.open.and_then(|id| notes.get(id)).unwrap();
            assert!(!open.title().is_empty());
            assert!(sample.warning().is_none());
        }
    }

    #[test]
    fn every_note_was_made_before_the_moment_and_has_a_title() {
        let sample = sample(State::Busy, Lang::Nl).unwrap();
        assert_eq!(sample.notes().len(), BUSY_NOTES);
        assert_eq!(written::NOTES.len(), BUSY_NOTES);
        for note in sample.notes().iter() {
            assert!(note.created_ms() < sample.now_ms());
            assert!(!note.title().is_empty());
        }
    }

    #[test]
    fn many_notes_have_titles_and_texts_that_do_not_fit() {
        for lang in Lang::ALL {
            let sample = sample(State::Busy, lang).unwrap();
            let notes = sample.notes();
            assert!(notes.iter().any(|note| note.title().chars().count() > 80));
            assert!(notes.iter().any(|note| note.text().lines().count() > 20));
        }
    }

    #[test]
    fn files_that_cannot_be_read_give_a_warning() {
        for lang in Lang::ALL {
            let sample = sample(State::Failing, lang).unwrap();
            assert_eq!(sample.loaded.unread(), 2);
            assert!(sample.warning().unwrap().contains('2'));
            assert_eq!(sample.notes().len(), written::ORDINARY);
        }
        let empty = sample(State::Empty, Lang::Nl).unwrap();
        assert!(empty.notes().is_empty() && empty.notes().deleted().is_empty());
    }
}
