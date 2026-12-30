//! The thread that fetches feeds and reads them.

use std::fmt;
use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::outcome::{self, Outcome};
use super::{Fetch, Request};
use crate::calendar::limits::{MAX_FEED_BYTES, SYNC_TIMEOUT_SECONDS};
use crate::platform::protect::SecretLink;

/// A calendar to fetch.
#[derive(Debug)]
pub struct Job {
    pub calendar: u32,
    /// Comes back with the result, to tell it from that of another fetch
    /// for the same calendar number.
    pub ticket: u64,
    pub link: SecretLink,
    pub etag: Option<String>,
    pub modified: Option<String>,
}

/// A fetch that ended.
#[derive(Debug)]
pub struct Done {
    pub calendar: u32,
    pub ticket: u64,
    pub outcome: Outcome,
}

/// Owns the thread. Jobs go in one by one and are done in that order;
/// what they came to is picked up with [`Worker::take`].
pub struct Worker {
    /// `None` once the worker is closing.
    jobs: Option<Sender<Job>>,
    done: Receiver<Done>,
    thread: Option<JoinHandle<()>>,
}

impl fmt::Debug for Worker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Worker").finish_non_exhaustive()
    }
}

impl Worker {
    /// Starts the thread. It sleeps until there is a job.
    ///
    /// `keep` gets every feed that came and reads as a calendar, as it
    /// came, to keep a copy of. `notify` is called after each job, to wake
    /// whoever picks up the results; both run on the worker's thread.
    pub fn start(
        fetcher: Box<dyn Fetch>,
        keep: impl Fn(u32, &[u8]) + Send + 'static,
        notify: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (jobs, inbox) = channel::<Job>();
        let (outbox, done) = channel::<Done>();
        let work = move || {
            // Ends when the owner drops its end of either channel.
            for job in inbox {
                let request = Request {
                    link: job.link.expose(),
                    etag: job.etag.as_deref(),
                    modified: job.modified.as_deref(),
                    max_bytes: MAX_FEED_BYTES,
                    timeout: Duration::from_secs(SYNC_TIMEOUT_SECONDS),
                };
                let result = fetcher.fetch(&request);
                let outcome = outcome::read(result, |body| keep(job.calendar, body));
                let done = Done {
                    calendar: job.calendar,
                    ticket: job.ticket,
                    outcome,
                };
                if outbox.send(done).is_err() {
                    break;
                }
                notify();
            }
        };
        let thread = thread::Builder::new()
            .name("calendar-sync".to_owned())
            .spawn(work)?;
        Ok(Self {
            jobs: Some(jobs),
            done,
            thread: Some(thread),
        })
    }

    /// Hands the worker a job. `false` when the thread is gone, in which
    /// case nothing will come of the job.
    pub fn send(&self, job: Job) -> bool {
        self.jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok())
    }

    /// The fetches that ended since the last call, without waiting.
    pub fn take(&self) -> Vec<Done> {
        self.done.try_iter().collect()
    }

    /// Stops the worker and waits for its thread, which first finishes
    /// the jobs it was given. What they came to is handed back.
    pub fn finish(mut self) -> Vec<Done> {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            // A worker that panicked has nothing more to hand over.
            let _ = thread.join();
        }
        self.take()
    }
}

/// Closes the worker without waiting: the thread ends by itself after the
/// fetch it is busy with, which has a timeout, and gives up the rest. An
/// app that is closing must not hang on a slow server.
impl Drop for Worker {
    fn drop(&mut self) {
        self.jobs = None;
    }
}
