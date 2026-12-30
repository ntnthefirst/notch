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

/// What may keep the thread from its work. The app never does; a test
/// does, to see that nothing is lost without a word.
pub trait Life: Send + Sync {
    /// Whether a thread may be started.
    fn may_start(&self) -> bool {
        true
    }

    /// Asked before every job; `false` ends the thread with the job not
    /// done, as a panic would.
    fn goes_on(&self) -> bool {
        true
    }
}

/// The life of a thread in the app.
pub(super) struct Always;

impl Life for Always {}

/// The thread's end of the news. However the thread ends, the channel is
/// closed first and the owner is woken to notice.
struct Teller {
    news: Option<Sender<News>>,
    wake: Wake,
}

impl Teller {
    fn tell(&self, said: News) {
        // Nobody is left to tell when the app is closing.
        if self
            .news
            .as_ref()
            .is_some_and(|news| news.send(said).is_ok())
        {
            (self.wake)();
        }
    }
}

impl Drop for Teller {
    fn drop(&mut self) {
        self.news = None;
        (self.wake)();
    }
}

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
    /// With the file that holds the note now: the move may have given it
    /// another number.
    Deleted(NoteId, bool, Option<u64>),
    Restored(NoteId, bool, Option<u64>),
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
                Some(News::Deleted(id, done, self.notes.file_of(id)))
            }
            Job::Restore(id) => {
                let done = matches!(self.store.restore(&mut self.notes, id), Ok(true));
                Some(News::Restored(id, done, self.notes.file_of(id)))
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

impl Disk {
    /// The notes as they are on disk, which the owner is told.
    fn load(store: NoteStore, lang: Lang, after: u64, teller: &Teller) -> Self {
        let mut loaded = store.load();
        loaded.notes.renumber_after(after);
        let open = store
            .last_open()
            .and_then(|file| loaded.notes.in_file(file));
        teller.tell(News::Loaded {
            notes: Box::new(loaded.notes.snapshot()),
            open,
            warning: loaded.warning(lang),
        });
        Self {
            store,
            notes: loaded.notes,
            open,
        }
    }
}

/// What a thread starts from.
pub(super) enum From {
    /// The files, read first. Their notes are numbered past `after`.
    Disk { after: u64 },
    /// The notes the app holds: they are not read over.
    Memory(Box<Notes>, Option<NoteId>),
}

impl Worker {
    /// Starts the thread. `None` when there is no thread to be had.
    pub(super) fn start(
        store: NoteStore,
        lang: Lang,
        wake: Wake,
        life: Arc<dyn Life>,
        from: From,
    ) -> Option<(Self, Receiver<News>)> {
        if !life.may_start() {
            return None;
        }
        let (jobs, waiting) = mpsc::channel::<Job>();
        let (news, arrived) = mpsc::channel();
        let (ending, ended) = mpsc::channel();
        let thread = thread::Builder::new().name("notch-notes".to_owned());
        let started = thread.spawn(move || {
            let _ending: Sender<()> = ending;
            let teller = Teller {
                news: Some(news),
                wake,
            };
            let mut disk = match from {
                From::Disk { after } => {
                    if !life.goes_on() {
                        return;
                    }
                    Disk::load(store, lang, after, &teller)
                }
                From::Memory(notes, open) => Disk {
                    store,
                    notes: *notes,
                    open,
                },
            };
            for job in waiting {
                if !life.goes_on() {
                    break;
                }
                if let Some(said) = disk.run(job) {
                    teller.tell(said);
                }
            }
        });
        started.ok()?;
        let jobs = Some(jobs);
        Some((Self { jobs, ended }, arrived))
    }

    /// Returns whether the thread took the job.
    pub(super) fn run(&self, job: Job) -> bool {
        self.jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok())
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
