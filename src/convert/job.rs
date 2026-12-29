//! A conversion that runs on a thread of its own.
//!
//! The host starts a [`Job`] with an [`Engine`], shows its progress, may
//! cancel it, and in the end gets what was made or a short reason why
//! nothing was.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use crate::strings::Text;
use crate::theme::convert::PROGRESS_STEP;

#[cfg(test)]
mod tests;

/// Progress is kept in thousandths, so it fits an atomic.
const DONE: u32 = 1_000;

/// Why an engine stopped before it was done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Cancelled,
    /// With a short sentence for the user.
    Failed(Text),
}

impl From<Text> for Stop {
    fn from(reason: Text) -> Self {
        Self::Failed(reason)
    }
}

/// One way of converting, with everything it needs to know already in it.
pub trait Engine: Send + 'static {
    /// Does the whole conversion and returns what it made: the new files,
    /// or the one new folder that holds them.
    ///
    /// It writes through [`super::output`], so nothing that exists is
    /// touched and nothing half-made is left behind, and it calls
    /// [`Task::check`] often enough for a cancel to be felt at once.
    fn run(&self, task: &Task) -> Result<Vec<PathBuf>, Stop>;
}

/// How a job ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The new files, or the one new folder that holds them.
    Done(Vec<PathBuf>),
    /// With a short sentence for the user.
    Failed(Text),
    Cancelled,
}

struct Shared {
    cancel: AtomicBool,
    progress: AtomicU32,
    announced: AtomicU32,
    outcome: Mutex<Option<Outcome>>,
    changed: Box<dyn Fn() + Send + Sync>,
}

impl Shared {
    fn finish(&self, outcome: Outcome) {
        if matches!(outcome, Outcome::Done(_)) {
            self.progress.store(DONE, Ordering::Relaxed);
        }
        *self.outcome.lock().unwrap_or_else(PoisonError::into_inner) = Some(outcome);
        (self.changed)();
    }
}

/// What an engine sees of the job it runs in.
pub struct Task {
    shared: Arc<Shared>,
}

impl Task {
    /// Stops the engine once the job was cancelled: `task.check()?`.
    pub fn check(&self) -> Result<(), Stop> {
        if self.shared.cancel.load(Ordering::Relaxed) {
            Err(Stop::Cancelled)
        } else {
            Ok(())
        }
    }

    /// The flag that is set when the job is cancelled, for code that
    /// watches it by itself, such as a helper program being run.
    pub fn cancel_flag(&self) -> &AtomicBool {
        &self.shared.cancel
    }

    /// Reports how far the work is, from 0 to 1. Progress never goes back.
    pub fn progress(&self, done: f32) {
        // A number that is not one counts as no progress.
        let thousandths = (done.clamp(0.0, 1.0) * DONE as f32) as u32;
        let shared = &self.shared;
        let reached = shared.progress.fetch_max(thousandths, Ordering::Relaxed);
        let reached = reached.max(thousandths);
        let announced = shared.announced.load(Ordering::Relaxed);
        if reached >= announced + PROGRESS_STEP {
            shared.announced.store(reached, Ordering::Relaxed);
            (shared.changed)();
        }
    }

    /// Reports progress within step `index` of `count` equal steps, such
    /// as one file out of several.
    pub fn progress_in(&self, index: usize, count: usize, done: f32) {
        let steps = count.max(1) as f32;
        self.progress((index as f32 + done.clamp(0.0, 1.0)) / steps);
    }
}

#[cfg(test)]
impl Task {
    /// A task without a job, for tests that run an engine directly.
    pub fn alone() -> Self {
        Self::watched(|| {})
    }

    fn watched(changed: impl Fn() + Send + Sync + 'static) -> Self {
        let shared = Shared {
            cancel: AtomicBool::new(false),
            progress: AtomicU32::new(0),
            announced: AtomicU32::new(0),
            outcome: Mutex::new(None),
            changed: Box::new(changed),
        };
        Self {
            shared: Arc::new(shared),
        }
    }

    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }

    pub fn reached(&self) -> f32 {
        self.shared.progress.load(Ordering::Relaxed) as f32 / DONE as f32
    }
}

/// A running or finished conversion. Dropping it cancels the work and
/// waits until the thread has cleaned up after itself.
pub struct Job {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Job {
    /// Starts the conversion. `changed` is called, on the thread that
    /// does the work, whenever progress has moved and when the job ends;
    /// it should only wake the host.
    pub fn start(engine: Box<dyn Engine>, changed: impl Fn() + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared {
            cancel: AtomicBool::new(false),
            progress: AtomicU32::new(0),
            announced: AtomicU32::new(0),
            outcome: Mutex::new(None),
            changed: Box::new(changed),
        });
        let task = Task {
            shared: Arc::clone(&shared),
        };
        let thread = std::thread::Builder::new().name("notch-convert".to_owned());
        let worker = thread.spawn(move || work(engine.as_ref(), &task)).ok();
        if worker.is_none() {
            shared.finish(Outcome::Failed(Text::ConvertFailed));
        }
        Self { shared, worker }
    }

    /// How far the work is, from 0 to 1.
    pub fn progress(&self) -> f32 {
        self.shared.progress.load(Ordering::Relaxed) as f32 / DONE as f32
    }

    /// Asks the work to stop. The outcome follows shortly.
    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }

    /// How the job ended, or `None` while it is still busy.
    pub fn outcome(&self) -> Option<Outcome> {
        let outcome = self.shared.outcome.lock();
        outcome.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Waits for the job to end.
    pub fn wait(mut self) -> Outcome {
        self.join();
        self.outcome()
            .unwrap_or(Outcome::Failed(Text::ConvertFailed))
    }

    fn join(&mut self) {
        if let Some(worker) = self.worker.take() {
            // The worker catches what its engine throws, so this cannot
            // fail in a way that matters here.
            let _ = worker.join();
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel();
        self.join();
    }
}

fn work(engine: &dyn Engine, task: &Task) {
    let outcome = match catch_unwind(AssertUnwindSafe(|| engine.run(task))) {
        Ok(Ok(made)) => Outcome::Done(made),
        Ok(Err(Stop::Cancelled)) => Outcome::Cancelled,
        Ok(Err(Stop::Failed(reason))) => Outcome::Failed(reason),
        Err(_) => Outcome::Failed(Text::ConvertFailed),
    };
    task.shared.finish(outcome);
}
