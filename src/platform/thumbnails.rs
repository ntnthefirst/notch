//! Real thumbnails of files: the pictures Explorer shows, made by the
//! shell.
//!
//! Making one can take a while. The shell may have to read a large file,
//! wake a disk, or run the code another program installed for its kind of
//! file. So it happens on a thread of its own and the thread that draws
//! never waits: it asks, draws the file by its kind for now, and is woken
//! when the picture is there.
//!
//! The preview that Space shows is such a thumbnail too, asked for at a
//! large size and drawn inside the panel. Windows offers programs no
//! public way to show a file the way a quick look would: what Explorer
//! has for it is not for others to call. An enlarged thumbnail is the
//! closest real thing, and it works for every kind of file that has a
//! thumbnail at all.

mod cache;
#[cfg(test)]
mod tests;
mod worker;

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cache::Cache;
use worker::{Job, Key, Made, Maker, Wake};

use crate::platform::bitmap::Pixels;
use crate::platform::files::is_whole;
use crate::theme::shelf::{
    PREVIEW_EDGE, THUMBNAIL_CACHE_BYTES, THUMBNAIL_CACHE_ENTRIES, THUMBNAIL_EDGE,
    THUMBNAIL_MAX_EDGE_PX, THUMBNAIL_MAX_WAITING, THUMBNAIL_STOP_WAIT,
};

/// What a thumbnail is for, which decides its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// A file on the shelf.
    Tile,
    /// The enlarged picture that Space shows.
    Preview,
}

impl Purpose {
    /// The longest side to ask for, in pixels, on a display with this
    /// scaling (1.0 is 100%).
    pub fn edge_px(self, scale: f32) -> u32 {
        let edge = match self {
            Self::Tile => THUMBNAIL_EDGE,
            Self::Preview => PREVIEW_EDGE,
        };
        // A float that is not a number becomes zero here, and the lower
        // bound makes one pixel of it.
        let pixels = (edge * scale).ceil() as u32;
        pixels.clamp(1, THUMBNAIL_MAX_EDGE_PX)
    }
}

/// The answer to asking for a thumbnail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// Here it is. For a file without a picture of its own this is the
    /// icon of its kind.
    Ready(Arc<Pixels>),
    /// It is being made, or will be asked again at the next drawing
    /// because too many are waiting already.
    Waiting,
    /// There is none: the file is gone or cannot be read. The answer
    /// stays this until the file is forgotten.
    Failed,
}

/// A request whose answer is still to come.
struct Pending {
    ticket: u64,
    key: Key,
}

/// The thumbnails of the files on the shelf, and the thread that makes
/// them. Lives on the thread that draws.
pub struct Thumbnails {
    /// Closed first when this value is dropped, which ends the thread.
    jobs: Option<Sender<Job>>,
    made: Receiver<Made>,
    worker: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    stop_wait: Duration,
    /// Pictures, and `None` for files that have none.
    cache: Cache<Key, Option<Arc<Pixels>>>,
    pending: Vec<Pending>,
    /// Requests the thread has not answered yet, also the ones nobody
    /// waits for any more.
    unanswered: usize,
    next_ticket: u64,
}

impl Thumbnails {
    /// Starts the thread that makes thumbnails. `wake` is called on that
    /// thread each time one is ready; it should do no more than tell the
    /// owner to call [`Self::take_finished`], such as by posting a
    /// message to its window.
    pub fn start(wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        let make: Maker = Box::new(worker::from_shell);
        Self::start_with(make, Box::new(wake), THUMBNAIL_STOP_WAIT)
    }

    /// Thumbnails that `make` paints, without asking the shell and what
    /// it runs for them.
    #[cfg(any(test, feature = "dev"))]
    pub fn painted(
        make: impl Fn(&Path, u32) -> Option<Pixels> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        Self::start_with(Box::new(make), Box::new(wake), THUMBNAIL_STOP_WAIT)
    }

    fn start_with(make: Maker, wake: Wake, stop_wait: Duration) -> io::Result<Self> {
        let (jobs, waiting_jobs) = mpsc::channel();
        let (made_sender, made) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let told_to_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("notch-thumbnails".to_owned())
            .spawn(move || worker::run(waiting_jobs, made_sender, told_to_stop, make, wake))?;
        Ok(Self {
            jobs: Some(jobs),
            made,
            worker: Some(worker),
            stop,
            stop_wait,
            cache: Cache::new(THUMBNAIL_CACHE_BYTES, THUMBNAIL_CACHE_ENTRIES),
            pending: Vec::new(),
            unanswered: 0,
            next_ticket: 0,
        })
    }

    /// The thumbnail of a file, no larger than `edge_px` pixels on its
    /// longest side, when it is in memory. When it is not, it is asked
    /// for, and the answer is [`Found::Waiting`]. Never waits.
    pub fn get(&mut self, path: &Path, edge_px: u32) -> Found {
        let key = Key {
            path: path.to_path_buf(),
            edge: edge_px.clamp(1, THUMBNAIL_MAX_EDGE_PX),
        };
        if let Some(kept) = self.cache.get(&key) {
            return kept.clone().map_or(Found::Failed, Found::Ready);
        }
        if !is_whole(path) {
            return Found::Failed;
        }
        if self.pending.iter().any(|pending| pending.key == key) {
            return Found::Waiting;
        }
        if self.unanswered >= THUMBNAIL_MAX_WAITING {
            return Found::Waiting;
        }
        let Some(jobs) = &self.jobs else {
            return Found::Failed;
        };
        let ticket = self.next_ticket;
        let job = Job {
            ticket,
            key: key.clone(),
        };
        if jobs.send(job).is_err() {
            // The thread is gone, so nothing will ever be made.
            return Found::Failed;
        }
        self.next_ticket += 1;
        self.unanswered += 1;
        self.pending.push(Pending { ticket, key });
        Found::Waiting
    }

    /// Takes in what the thread made since the last call. Returns how
    /// many answers arrived that someone was waiting for: when that is
    /// not zero, there is something new to draw.
    pub fn take_finished(&mut self) -> usize {
        let mut arrived = 0;
        loop {
            match self.made.try_recv() {
                Ok(made) => arrived += usize::from(self.take_in(made)),
                Err(TryRecvError::Empty) => return arrived,
                Err(TryRecvError::Disconnected) => {
                    // The thread ended by itself. Nothing that was
                    // waiting will come, so it is free to be asked
                    // again, which then says so.
                    arrived += self.pending.len();
                    self.pending.clear();
                    self.unanswered = 0;
                    return arrived;
                }
            }
        }
    }

    fn take_in(&mut self, made: Made) -> bool {
        self.unanswered = self.unanswered.saturating_sub(1);
        let wanted = |pending: &Pending| pending.ticket == made.ticket;
        let Some(index) = self.pending.iter().position(wanted) else {
            // Called off in the meantime.
            return false;
        };
        self.pending.swap_remove(index);
        let bytes = made
            .pixels
            .as_ref()
            .map_or(0, |pixels| pixels.bytes().len());
        self.cache.put(made.key, made.pixels.map(Arc::new), bytes);
        true
    }

    /// Lets go of every thumbnail of a file, and of the answer that it
    /// has none. For a file that left the shelf, changed, or came back.
    pub fn forget(&mut self, path: &Path) {
        self.cache.remove_where(|key| key.path == path);
        self.pending.retain(|pending| pending.key.path != path);
    }

    /// Lets go of everything in memory, such as when the panel hides.
    pub fn clear(&mut self) {
        self.cache.clear();
        self.pending.clear();
    }

    /// Bytes of pixels held in memory right now.
    pub const fn kept_bytes(&self) -> usize {
        self.cache.bytes()
    }
}

impl Drop for Thumbnails {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // With nothing left to ask, the thread ends once the picture it
        // is working on is done.
        self.jobs = None;
        let deadline = Instant::now() + self.stop_wait;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.made.recv_timeout(left) {
                Ok(_) => {}
                Err(RecvTimeoutError::Disconnected) => break,
                // Code of another program is taking its time inside the
                // shell, and there is no safe way to stop it. The thread
                // is left to end by itself: it holds nothing of ours but
                // its own two ends of the channels.
                Err(RecvTimeoutError::Timeout) => return,
            }
        }
        if let Some(worker) = self.worker.take() {
            // The thread has let go of its end, so it is on its way out.
            let _ = worker.join();
        }
    }
}
