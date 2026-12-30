//! The thread that fetches feeds and reads them.

use std::fmt;
use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};

use super::outcome::{self, Failure, Outcome};
use crate::calendar::limits::{MAX_FEED_BYTES, SYNC_STEP_MS, SYNC_TIMEOUT_SECONDS};
use crate::net::{Fetcher, HttpsUrl, Purpose, Request, Response, follow};
use crate::platform::protect::{MAX_LINK_BYTES, SecretLink};
use crate::theme::clock::SECOND_MS;
use crate::theme::net::URL_MAX_CHARS;

/// What a calendar is asked for.
const ACCEPT: &str = "text/calendar";

// Every link that is kept fits in a request.
const _: () = assert!(MAX_LINK_BYTES <= URL_MAX_CHARS);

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
        fetcher: Box<dyn Fetcher + Send>,
        keep: impl Fn(u32, &[u8]) + Send + 'static,
        notify: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (jobs, inbox) = channel::<Job>();
        let (outbox, done) = channel::<Done>();
        let work = move || {
            // Ends when the owner drops its end of either channel.
            for job in inbox {
                let answer = ask(fetcher.as_ref(), &job);
                let outcome = outcome::read(answer, |body| keep(job.calendar, body));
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

/// Asks the server behind the link of a job for its feed, and follows it
/// to wherever that server sends the request on.
///
/// The link is held to the rules of every address the app asks. It is in
/// the open only here, for as long as the request lasts.
fn ask(fetcher: &dyn Fetcher, job: &Job) -> Result<Response, Failure> {
    let link = job.link.expose();
    // What follows a `#` is for whoever opens a page, never for a server.
    let link = link.split('#').next().unwrap_or(link);
    let url = HttpsUrl::parse(link, Purpose::Source)?;
    let request = Request {
        url: &url,
        accept: ACCEPT,
        etag: job.etag.as_deref(),
        modified: job.modified.as_deref(),
        timeout_ms: SYNC_STEP_MS,
        total_ms: SYNC_TIMEOUT_SECONDS * SECOND_MS,
        max_bytes: MAX_FEED_BYTES,
    };
    Ok(follow(fetcher, &request)?)
}

/// Closes the worker without waiting: the thread ends by itself after the
/// fetch it is busy with, which has a timeout, and gives up the rest. An
/// app that is closing must not hang on a slow server.
impl Drop for Worker {
    fn drop(&mut self) {
        self.jobs = None;
    }
}
