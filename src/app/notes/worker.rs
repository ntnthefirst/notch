//! The thread that reads and writes the notes. It keeps its own copy of
//! them, which the store works on, so the disk never makes typing wait.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;

use crate::notes::model::{Note, NoteId, Notes, Stamp};
use crate::notes::store::NoteStore;
use crate::strings::Lang;
use crate::theme::notes::STOP_WAIT;

/// Tells the owner, from any thread, that there is news.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What to do with the files, in the order it was asked.
pub(super) enum Job {
    /// Write this note, which is as `stamp` says it was.
    Save {
        note: Box<Note>,
        stamp: Stamp,
        now_ms: u64,
    },
    /// Move it to the deleted notes, written first.
    Delete {
        note: Box<Note>,
        now_ms: u64,
    },
    Restore(NoteId),
    Purge(NoteId),
    /// This note is the open one now.
    Open(NoteId),
}

/// How a job went.
pub(super) enum News {
    Loaded {
        notes: Box<Notes>,
        /// The note that was open last.
        open: Option<NoteId>,
        /// What could not be read.
        warning: Option<String>,
    },
    Saved {
        id: NoteId,
        stamp: Stamp,
        file: Option<u64>,
        done: bool,
    },
    Deleted(NoteId, bool),
    Restored(NoteId, bool),
    Purged(NoteId, bool),
}

/// The files and the copy of the notes that goes with them.
struct Disk {
    store: NoteStore,
    notes: Notes,
    open: Option<NoteId>,
}

impl Disk {
    fn run(&mut self, job: Job) -> Option<News> {
        match job {
            Job::Save {
                note,
                stamp,
                now_ms,
            } => {
                let id = note.id();
                self.notes.put(*note);
                let done = self.store.save(&mut self.notes, id, now_ms).is_ok();
                if self.open == Some(id) {
                    self.keep_open(id);
                }
                let file = self.notes.file_of(id);
                Some(News::Saved {
                    id,
                    stamp,
                    file,
                    done,
                })
            }
            Job::Delete { note, now_ms } => {
                let id = note.id();
                self.notes.put(*note);
                let done = self.store.delete(&mut self.notes, id, now_ms).is_ok();
                Some(News::Deleted(id, done))
            }
            Job::Restore(id) => {
                let done = matches!(self.store.restore(&mut self.notes, id), Ok(true));
                Some(News::Restored(id, done))
            }
            Job::Purge(id) => {
                let done = matches!(self.store.purge(&mut self.notes, id), Ok(true));
                Some(News::Purged(id, done))
            }
            Job::Open(id) => {
                self.open = Some(id);
                self.keep_open(id);
                None
            }
        }
    }

    fn keep_open(&self, id: NoteId) {
        if let Some(file) = self.notes.file_of(id) {
            // Only which note comes up after a restart hangs on this: a
            // failure is not worth a sentence.
            let _ = self.store.keep_open(file);
        }
    }
}

pub(super) struct Worker {
    /// Closed first when this is dropped, which ends the thread.
    jobs: Option<Sender<Job>>,
    /// Closed by the thread when it ends.
    ended: Receiver<()>,
}

impl Worker {
    /// Starts the thread, which reads the notes first. `None` when
    /// Windows gives no thread.
    pub(super) fn start(
        store: NoteStore,
        lang: Lang,
        wake: Wake,
    ) -> Option<(Self, Receiver<News>)> {
        let (jobs, waiting) = mpsc::channel::<Job>();
        let (news, arrived) = mpsc::channel();
        let (ending, ended) = mpsc::channel();
        let thread = thread::Builder::new().name("notch-notes".to_owned());
        let started = thread.spawn(move || {
            let _ending: Sender<()> = ending;
            let tell = |said| {
                // Nobody is left to tell when the app is closing.
                if news.send(said).is_ok() {
                    wake();
                }
            };
            let loaded = store.load();
            let open = store
                .last_open()
                .and_then(|file| loaded.notes.in_file(file));
            tell(News::Loaded {
                notes: Box::new(loaded.notes.snapshot()),
                open,
                warning: loaded.warning(lang),
            });
            let mut disk = Disk {
                store,
                notes: loaded.notes,
                open,
            };
            for job in waiting {
                if let Some(said) = disk.run(job) {
                    tell(said);
                }
            }
        });
        started.ok()?;
        let jobs = Some(jobs);
        Some((Self { jobs, ended }, arrived))
    }

    pub(super) fn run(&self, job: Job) {
        if let Some(jobs) = &self.jobs {
            // The thread only goes when this end is closed.
            let _ = jobs.send(job);
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // What was asked is still done, above all the last save. A disk
        // that does not answer must not keep the app from closing.
        self.jobs = None;
        match self.ended.recv_timeout(STOP_WAIT) {
            Ok(()) | Err(RecvTimeoutError::Disconnected | RecvTimeoutError::Timeout) => {}
        }
    }
}
