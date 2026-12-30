//! The app behind the notes page: it keeps the notes, carries out what is
//! typed, has them written, and lends the page what it shows.
//!
//! What the run loop does with it, all on the thread of the window:
//!
//! - It makes one with [`NotesApp::start`]. The `wake` it gives is called
//!   on another thread; it posts a message to the window, and on that
//!   message the loop calls [`NotesApp::take_in`] and draws when that
//!   returns true.
//! - It lends [`NotesApp::model`] as `Models::notes` in every context.
//! - After every frame and all input it passes the wants of the host to
//!   [`NotesApp::set_wants`]. That opens a note to type in, and writes
//!   what was typed when the page goes, so a panel that hides has to pass
//!   `Wants::NONE`.
//! - `Effect::Notes` goes to [`NotesApp::carry_out`], and the effects that
//!   returns (the clipboard) are carried out like any other.
//!   `Effect::Take(Action::Note)`, also from `handed`, goes to
//!   [`NotesApp::take`]; the panel then opens on the notes.
//! - While [`NotesApp::timer_ms`] gives a time, one timer is set to it,
//!   and [`NotesApp::tick`] is called when it fires.
//!
//! The time here is milliseconds since 1970. Dropping it writes what is
//! not written yet.

mod edit;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;
mod worker;

use std::sync::mpsc::Receiver;

use crate::notes::model::{NoteId, Notes};
use crate::notes::store::{Autosave, NoteStore};
use crate::pages::{Effect, Host, NotesEffect, NotesModel, Want, Wants};
use crate::shelf::targets::Action;
use crate::storage::DataDir;
use crate::strings::{Lang, Text};
pub use worker::Wake;
use worker::{Job, News, Worker};

pub struct NotesApp {
    lang: Lang,
    /// `None` while they are being read.
    notes: Option<Notes>,
    open: Option<NoteId>,
    /// What went wrong last, and what could not be read.
    problem: Option<Text>,
    warning: Option<String>,
    /// The page is on screen.
    shown: bool,
    /// The notes that are on their way to the disk.
    writing: Vec<NoteId>,
    /// Text that was dropped before the notes were read.
    waiting: Vec<String>,
    /// The last time that was passed in, for the last save.
    now_ms: u64,
    worker: Option<Worker>,
    news: Option<Receiver<News>>,
}

impl NotesApp {
    /// Starts reading the notes in `data`.
    pub fn start(data: DataDir, lang: Lang, wake: Wake) -> Self {
        let started = Worker::start(NoteStore::new(data), lang, wake);
        let (worker, news) = started.unzip();
        // Without a thread nothing is read or written: the page says so
        // and still takes what is typed.
        let failed = worker.is_none();
        Self {
            lang,
            notes: failed.then(Notes::default),
            open: None,
            problem: failed.then_some(Text::NotesNotSaved),
            warning: None,
            shown: false,
            writing: Vec::new(),
            waiting: Vec::new(),
            now_ms: 0,
            worker,
            news,
        }
    }

    /// What the page shows, or `None` while the notes are being read.
    pub fn model(&self) -> Option<NotesModel<'_>> {
        let problem = self.problem.map(|text| text.get(self.lang));
        Some(NotesModel {
            notes: self.notes.as_ref()?,
            open: self.open,
            problem: problem.or(self.warning.as_deref()),
        })
    }

    /// What the page on screen wants now.
    pub fn set_wants(&mut self, wants: Wants, now_ms: u64) {
        self.now_ms = now_ms;
        let shown = wants.has(Want::Notes);
        if shown {
            self.ensure_open(now_ms);
        } else if self.shown {
            self.save_where(now_ms, |_| true);
        }
        self.shown = shown;
    }

    /// Does what the page asked. Returns what that asks for in turn.
    pub fn carry_out(&mut self, effect: NotesEffect, host: &mut Host, now_ms: u64) -> Vec<Effect> {
        self.now_ms = now_ms;
        self.problem = None;
        match effect {
            NotesEffect::New => self.start_note(now_ms),
            NotesEffect::Open(id) => self.open_note(id),
            NotesEffect::Pin(id, pinned) => {
                if let Some(note) = self.notes.as_mut().and_then(|notes| notes.get_mut(id)) {
                    note.set_pinned(pinned, now_ms);
                }
            }
            NotesEffect::Delete(id) => self.delete(id, now_ms),
            NotesEffect::Restore(id) => self.restore(id),
            NotesEffect::Purge(id) => {
                // It goes from the list when its file is gone.
                let known = |notes: &Notes| notes.get_deleted(id).is_some();
                if self.notes.as_ref().is_some_and(known) {
                    self.run(Job::Purge(id));
                }
            }
            NotesEffect::Edit(id, edit) => {
                // What was typed belongs to the note that was open then,
                // and only the open one has its field on screen.
                let notes = self.notes.as_mut().filter(|_| self.open == Some(id));
                if let Some(note) = notes.and_then(|notes| notes.get_mut(id)) {
                    return edit::carry_out(note, edit, host, now_ms);
                }
            }
            NotesEffect::Tick(id, at) => {
                if let Some(note) = self.notes.as_mut().and_then(|notes| notes.get_mut(id)) {
                    note.toggle_check(now_ms, at);
                }
            }
        }
        Vec::new()
    }

    /// Takes text that was dropped or handed over. Returns whether the
    /// panel has to open on the notes.
    pub fn take(&mut self, action: Action, now_ms: u64) -> bool {
        let Action::Note(text) = action else {
            return false;
        };
        self.now_ms = now_ms;
        let Some(notes) = self.notes.as_mut() else {
            self.waiting.push(text);
            return true;
        };
        if let Some(id) = notes.create_from_text(now_ms, &text) {
            self.open_note(id);
        }
        true
    }

    /// How long until something has to be written.
    pub fn timer_ms(&self, now_ms: u64) -> Option<u64> {
        let rule = Autosave::default();
        let waiting = self.notes.as_ref()?.iter();
        waiting
            .filter(|note| !self.writing.contains(&note.id()))
            .filter_map(|note| note.unsaved())
            .map(|unsaved| rule.wait_ms(unsaved, now_ms))
            .min()
    }

    /// Has the notes written whose changes waited long enough.
    pub fn tick(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
        let rule = Autosave::default();
        let writing = self.writing.clone();
        self.save_where(now_ms, |note| {
            let due = |unsaved| rule.is_due(unsaved, now_ms);
            !writing.contains(&note.id()) && note.unsaved().is_some_and(due)
        });
    }

    /// Takes in what the thread of the disk has done. Returns whether
    /// there is something new to draw.
    pub fn take_in(&mut self, now_ms: u64) -> bool {
        self.now_ms = now_ms;
        let mut fresh = false;
        while let Some(news) = self.news.as_ref().and_then(|news| news.try_recv().ok()) {
            self.hear(news, now_ms);
            fresh = true;
        }
        fresh
    }

    fn hear(&mut self, news: News, now_ms: u64) {
        match news {
            News::Loaded {
                notes,
                open,
                warning,
            } => {
                self.notes = Some(*notes);
                self.open = open;
                self.warning = warning;
                for text in std::mem::take(&mut self.waiting) {
                    self.take(Action::Note(text), now_ms);
                }
                if self.shown {
                    self.ensure_open(now_ms);
                }
            }
            News::Saved {
                id,
                stamp,
                file,
                done,
            } => {
                self.writing.retain(|writing| *writing != id);
                let Some(notes) = self.notes.as_mut() else {
                    return;
                };
                if done {
                    notes.written(id, stamp, file);
                    self.problem = self.problem.filter(|text| *text != Text::NotesNotSaved);
                } else {
                    notes.not_written(id, now_ms);
                    self.problem = Some(Text::NotesNotSaved);
                }
            }
            News::Deleted(id, false) => {
                if self.notes.as_mut().is_some_and(|notes| notes.restore(id)) {
                    self.open_note(id);
                }
                self.problem = Some(Text::NotesNotDeleted);
            }
            News::Restored(id, false) => {
                if let Some(notes) = self.notes.as_mut() {
                    notes.delete(id);
                }
                self.open = self.open.filter(|open| *open != id);
                self.ensure_open(now_ms);
                self.problem = Some(Text::NotesNotRestored);
            }
            News::Purged(id, true) => {
                if let Some(notes) = self.notes.as_mut() {
                    notes.purge(id);
                }
            }
            News::Purged(_, false) => self.problem = Some(Text::NotesNotPurged),
            News::Deleted(_, true) | News::Restored(_, true) => {}
        }
    }

    fn run(&self, job: Job) {
        if let Some(worker) = &self.worker {
            worker.run(job);
        }
    }

    fn save_where(&mut self, now_ms: u64, due: impl Fn(&crate::notes::model::Note) -> bool) {
        let Some(notes) = &self.notes else {
            return;
        };
        for note in notes.iter().filter(|note| note.unsaved().is_some()) {
            if !due(note) {
                continue;
            }
            self.writing.push(note.id());
            if let Some(worker) = &self.worker {
                worker.run(Job::Save {
                    note: Box::new(note.snapshot()),
                    stamp: note.stamp(),
                    now_ms,
                });
            }
        }
    }

    /// There is always a note to type in.
    fn ensure_open(&mut self, now_ms: u64) {
        let Some(notes) = self.notes.as_mut() else {
            return;
        };
        if self.open.is_some_and(|id| notes.get(id).is_some()) {
            return;
        }
        let id = notes.create(now_ms);
        self.open_note(id);
    }

    fn start_note(&mut self, now_ms: u64) {
        let Some(notes) = self.notes.as_mut() else {
            return;
        };
        let open = self.open.and_then(|id| notes.get(id));
        if open.is_some_and(|note| note.is_blank()) {
            return;
        }
        let id = notes.create(now_ms);
        self.open_note(id);
    }

    fn open_note(&mut self, id: NoteId) {
        let Some(notes) = self.notes.as_mut() else {
            return;
        };
        if notes.get(id).is_none() {
            return;
        }
        let left = self.open.filter(|left| *left != id);
        // A note that was started and left empty simply goes: it has no
        // file and nothing to bring back.
        let empty = |left| {
            let note = notes.get(left);
            note.is_some_and(|note| note.is_blank() && notes.file_of(left).is_none())
        };
        if let Some(left) = left.filter(|left| empty(*left) && !self.writing.contains(left)) {
            notes.delete(left);
        }
        self.open = Some(id);
        self.run(Job::Open(id));
    }

    fn delete(&mut self, id: NoteId, now_ms: u64) {
        let Some(notes) = self.notes.as_mut() else {
            return;
        };
        let Some(note) = notes.get(id).map(|note| Box::new(note.snapshot())) else {
            return;
        };
        notes.delete(id);
        if self.open == Some(id) {
            self.open = None;
            match notes.ordered().first().map(|next| next.id()) {
                Some(next) => self.open_note(next),
                None => self.ensure_open(now_ms),
            }
        }
        self.run(Job::Delete { note, now_ms });
    }

    fn restore(&mut self, id: NoteId) {
        if self.notes.as_mut().is_some_and(|notes| notes.restore(id)) {
            self.run(Job::Restore(id));
            self.open_note(id);
        }
    }
}

impl Drop for NotesApp {
    fn drop(&mut self) {
        // Also what is on its way already: that attempt may fail.
        self.save_where(self.now_ms, |_| true);
    }
}
