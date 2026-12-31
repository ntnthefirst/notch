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
//!
//! A thread of its own writes. When it is gone, the next thing to write
//! starts another, and as long as something typed is not on disk the page
//! says so.

mod disk;
mod edit;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;
mod worker;

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use crate::notes::model::{NoteId, Notes};
use crate::notes::store::{Autosave, Loaded};
use crate::pages::{Effect, Host, NotesEffect, NotesModel, Want, Wants};
use crate::shelf::targets::Action;
use crate::storage::DataDir;
use crate::strings::{Lang, Text};
use disk::Move;
use worker::{Always, From, Job, News, Worker};
pub use worker::{Life, Wake};

pub struct NotesApp {
    lang: Lang,
    data: DataDir,
    wake: Wake,
    life: Arc<dyn Life>,
    /// `None` while they are being read.
    notes: Option<Notes>,
    /// The notes held here were started without the ones in the files.
    unread: bool,
    open: Option<NoteId>,
    /// What went wrong last with deleting or bringing back.
    problem: Option<Text>,
    /// How many files could not be read, and the sentence about it.
    unread_files: usize,
    warning: Option<String>,
    /// The page is on screen.
    shown: bool,
    /// The notes that are on their way to the disk.
    writing: Vec<NoteId>,
    /// The notes that could not be written and have not been since.
    unwritten: Vec<NoteId>,
    moving: Vec<Move>,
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
        Self::start_with(data, lang, wake, Arc::new(Always))
    }

    /// As [`NotesApp::start`], with a say in the life of the thread.
    pub fn start_with(data: DataDir, lang: Lang, wake: Wake, life: Arc<dyn Life>) -> Self {
        let mut app = Self {
            lang,
            data,
            wake,
            life,
            notes: None,
            unread: false,
            open: None,
            problem: None,
            unread_files: 0,
            warning: None,
            shown: false,
            writing: Vec::new(),
            unwritten: Vec::new(),
            moving: Vec::new(),
            waiting: Vec::new(),
            now_ms: 0,
            worker: None,
            news: None,
        };
        // Without a thread nothing is read or written: the page says so
        // and still takes what is typed.
        if !app.start_thread(From::Disk { after: 0 }) {
            app.notes = Some(Notes::default());
            app.unread = true;
        }
        app
    }

    /// Sentences from now on are in `lang`, also the one about files that
    /// could not be read: it stays for as long as the app runs.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        self.warning = Loaded::warning_of(self.unread_files, lang);
    }

    /// The sentence about what went wrong. That something is not saved
    /// stays for as long as it is so.
    fn sentence(&self) -> Option<&str> {
        let not_saved = Some(Text::NotesNotSaved);
        let said = if self.unwritten.is_empty() {
            let stopped = not_saved.filter(|_| self.worker.is_none());
            self.problem.or(stopped)
        } else {
            not_saved
        };
        let said = said.map(|text| text.get(self.lang));
        said.or(self.warning.as_deref())
    }

    /// What the page shows, or `None` while the notes are being read.
    pub fn model(&self) -> Option<NotesModel<'_>> {
        Some(NotesModel {
            notes: self.notes.as_ref()?,
            open: self.open,
            problem: self.sentence(),
        })
    }

    /// What the page on screen wants now.
    pub fn set_wants(&mut self, wants: Wants, now_ms: u64) {
        self.now_ms = now_ms;
        let shown = wants.has(Want::Notes);
        if shown {
            if self.unread {
                self.revive(now_ms);
            }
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
            NotesEffect::Restore(id) => self.restore(id, now_ms),
            NotesEffect::Purge(id) => {
                // It goes from the list when its file is gone.
                self.revive(now_ms);
                let known = |notes: &Notes| notes.get_deleted(id).is_some();
                if self.notes.as_ref().is_some_and(known) {
                    self.send(Job::Purge(id), Move::Purge(id), now_ms);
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
            self.unwritten.retain(|unwritten| *unwritten != left);
        }
        self.open = Some(id);
        // Which note comes up next time is not worth a new thread.
        if let Some(worker) = &self.worker {
            worker.run(Job::Open(id));
        }
    }

    fn delete(&mut self, id: NoteId, now_ms: u64) {
        self.revive(now_ms);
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
        self.send(Job::Delete { note, now_ms }, Move::Delete(id), now_ms);
    }

    fn restore(&mut self, id: NoteId, now_ms: u64) {
        self.revive(now_ms);
        if self.notes.as_mut().is_some_and(|notes| notes.restore(id)) {
            self.open_note(id);
            self.send(Job::Restore(id), Move::Restore(id), now_ms);
        }
    }
}

impl Drop for NotesApp {
    fn drop(&mut self) {
        // Also what is on its way already: that attempt may fail.
        self.save_where(self.now_ms, |_| true);
    }
}
