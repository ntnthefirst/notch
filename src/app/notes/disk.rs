//! The app's side of the thread that writes: what it is asked, what it
//! answers, and what happens when it is gone.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use super::NotesApp;
use super::worker::{From, Job, News, Worker};
use crate::notes::model::{Note, NoteId, Notes};
use crate::notes::store::Loaded;
use crate::notes::store::NoteStore;
use crate::shelf::targets::Action;
use crate::strings::Text;

/// Where the numbers of notes start that are read while other notes are
/// held already: far past what typing in one run can reach.
const READ_LATE_AFTER: u64 = 1 << 32;

/// A change to the files that has not been answered.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Move {
    Delete(NoteId),
    Restore(NoteId),
    Purge(NoteId),
}

impl Move {
    /// The news that it did not happen.
    const fn failed(self) -> News {
        match self {
            Self::Delete(id) => News::Deleted(id, false, None),
            Self::Restore(id) => News::Restored(id, false, None),
            Self::Purge(id) => News::Purged(id, false),
        }
    }
}

/// The job that writes `note` as it is now.
fn save(note: &Note, now_ms: u64) -> Job {
    Job::Save {
        note: Box::new(note.snapshot()),
        stamp: note.stamp(),
        now_ms,
    }
}

impl NotesApp {
    pub(super) fn start_thread(&mut self, from: From) -> bool {
        let store = NoteStore::new(self.data.clone());
        let (wake, life) = (Arc::clone(&self.wake), Arc::clone(&self.life));
        let started = Worker::start(store, wake, life, from);
        (self.worker, self.news) = started.unzip();
        self.worker.is_some()
    }

    /// Starts a new thread when the old one is gone, with the notes held
    /// here as its copy. When those were never read from the files, the
    /// thread reads them first.
    pub(super) fn revive(&mut self, now_ms: u64) {
        self.take_in(now_ms);
        if self.worker.is_some() {
            return;
        }
        if let Some(notes) = &self.notes {
            let from = if self.unread {
                From::Disk {
                    after: READ_LATE_AFTER,
                }
            } else {
                From::Memory(Box::new(notes.snapshot()), self.open)
            };
            self.start_thread(from);
        }
    }

    /// The thread is gone: what it had not answered has failed.
    pub(super) fn lost(&mut self, now_ms: u64) {
        self.worker = None;
        let arrived = self.news.take();
        for news in arrived.iter().flat_map(Receiver::try_iter) {
            self.hear(news, now_ms);
        }
        if self.notes.is_none() {
            self.notes = Some(Notes::default());
            self.unread = true;
            for text in std::mem::take(&mut self.waiting) {
                self.take(Action::Note(text), now_ms);
            }
            if self.shown {
                self.ensure_open(now_ms);
            }
        }
        for id in std::mem::take(&mut self.writing) {
            self.not_written(id, now_ms);
        }
        for moved in std::mem::take(&mut self.moving) {
            self.hear(moved.failed(), now_ms);
        }
    }

    fn not_written(&mut self, id: NoteId, now_ms: u64) {
        self.writing.retain(|writing| *writing != id);
        if let Some(notes) = self.notes.as_mut() {
            notes.not_written(id, now_ms);
        }
        if !self.unwritten.contains(&id) {
            self.unwritten.push(id);
        }
    }

    /// Takes in what the thread of the disk has done. Returns whether
    /// there is something new to draw.
    pub fn take_in(&mut self, now_ms: u64) -> bool {
        self.now_ms = now_ms;
        let mut fresh = false;
        while let Some(news) = self.news.as_ref().map(Receiver::try_recv) {
            match news {
                Ok(news) => self.hear(news, now_ms),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.lost(now_ms),
            }
            fresh = true;
        }
        fresh
    }

    fn hear(&mut self, news: News, now_ms: u64) {
        match news {
            News::Loaded {
                notes,
                open,
                unread,
            } => {
                self.unread_files = unread;
                self.warning = Loaded::warning_of(unread, self.lang);
                self.read(*notes, open);
                self.take_waiting(now_ms);
            }
            News::Saved {
                id, done: false, ..
            } => self.not_written(id, now_ms),
            News::Saved {
                id, stamp, file, ..
            } => {
                self.writing.retain(|writing| *writing != id);
                self.unwritten.retain(|unwritten| *unwritten != id);
                if let Some(notes) = self.notes.as_mut() {
                    notes.written(id, stamp, file);
                }
            }
            News::Deleted(id, false, file) => self.not_deleted(id, file),
            News::Restored(id, false, file) => {
                self.note_is_in(id, file);
                self.answered(Move::Restore(id));
                self.put_back(id, now_ms);
                self.problem = Some(Text::NotesNotRestored);
            }
            News::Purged(id, true) => {
                self.answered(Move::Purge(id));
                self.unwritten.retain(|unwritten| *unwritten != id);
                if let Some(notes) = self.notes.as_mut() {
                    notes.purge(id);
                }
            }
            News::Purged(id, false) => {
                self.answered(Move::Purge(id));
                self.problem = Some(Text::NotesNotPurged);
            }
            News::Deleted(id, true, file) => {
                self.note_is_in(id, file);
                // It was written on its way to the deleted ones.
                self.answered(Move::Delete(id));
                self.unwritten.retain(|unwritten| *unwritten != id);
            }
            News::Restored(id, true, file) => {
                self.note_is_in(id, file);
                self.answered(Move::Restore(id));
            }
        }
    }

    /// A note that could not be deleted comes back where it was.
    fn not_deleted(&mut self, id: NoteId, file: Option<u64>) {
        self.note_is_in(id, file);
        self.answered(Move::Delete(id));
        if self.notes.as_mut().is_some_and(|notes| notes.restore(id)) {
            self.open_note(id);
        }
        self.problem = Some(Text::NotesNotDeleted);
    }

    /// What waited for the notes to be read is carried out now.
    fn take_waiting(&mut self, now_ms: u64) {
        for text in std::mem::take(&mut self.waiting) {
            self.take(Action::Note(text), now_ms);
        }
        if self.shown {
            self.ensure_open(now_ms);
        }
    }

    /// Keeps track of the file of a note, so that a thread started from
    /// the notes held here never takes another note's file for it.
    fn note_is_in(&mut self, id: NoteId, file: Option<u64>) {
        if let Some(notes) = self.notes.as_mut() {
            notes.held_in(id, file);
        }
    }

    /// The notes of the files are here. What was typed while there were
    /// none stays, beside them, and stays on screen.
    fn read(&mut self, stored: Notes, last_open: Option<NoteId>) {
        self.unread = false;
        let Some(notes) = self.notes.as_mut() else {
            self.notes = Some(stored);
            self.open = last_open;
            return;
        };
        notes.adopt(stored);
        let typed = self.open.and_then(|open| notes.get(open));
        if typed.is_none_or(|note| note.is_blank()) {
            if let Some(last) = last_open {
                self.open_note(last);
            }
        }
    }

    fn answered(&mut self, moved: Move) {
        self.moving.retain(|moving| *moving != moved);
    }

    /// Puts a note that could not be brought back with the deleted ones
    /// again, and another one on screen.
    fn put_back(&mut self, id: NoteId, now_ms: u64) {
        let Some(notes) = self.notes.as_mut() else {
            return;
        };
        notes.delete(id);
        self.open = self.open.filter(|open| *open != id);
        let next = notes.ordered().first().map(|note| note.id());
        if let (None, Some(next)) = (self.open, next) {
            self.open_note(next);
        }
        self.ensure_open(now_ms);
    }

    /// Asks for a change to the files. One that is not taken has failed.
    pub(super) fn send(&mut self, job: Job, moved: Move, now_ms: u64) {
        if self.worker.as_ref().is_some_and(|worker| worker.run(job)) {
            self.moving.push(moved);
        } else {
            self.lost(now_ms);
            self.hear(moved.failed(), now_ms);
        }
    }

    pub(super) fn save_where(&mut self, now_ms: u64, due: impl Fn(&Note) -> bool) {
        let unsaved = |notes: &Notes| notes.iter().any(|note| note.unsaved().is_some());
        if !self.notes.as_ref().is_some_and(unsaved) {
            return;
        }
        self.revive(now_ms);
        let Some(notes) = &self.notes else {
            return;
        };
        let due = notes
            .iter()
            .filter(|note| note.unsaved().is_some() && due(note));
        let jobs: Vec<(NoteId, Job)> = due.map(|note| (note.id(), save(note, now_ms))).collect();
        for (id, job) in jobs {
            if self.worker.as_ref().is_some_and(|worker| worker.run(job)) {
                self.writing.push(id);
            } else {
                self.lost(now_ms);
                self.not_written(id, now_ms);
            }
        }
    }
}
