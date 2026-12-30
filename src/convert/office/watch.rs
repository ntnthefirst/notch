//! Keeping an eye on the thread that talks to Office: is it done, was
//! the job cancelled, or does Office hang?

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use super::driver::Event;
use super::{Made, Office, Patience, Program};
use crate::convert::job::{Stop, Task};
use crate::platform::office::begun;
use crate::strings::Text;
use crate::theme::convert::OFFICE_POLL;

/// How far the program is that the driver works with.
#[derive(Debug, PartialEq)]
pub(super) enum Stage {
    Idle,
    /// It is being started, next to these processes of it.
    Starting(Program, Vec<u32>),
    /// It runs, in this process if that is ours to end.
    Running(Program, Option<u32>),
}

/// The driver as the thread of the job sees it.
pub(super) struct Watched {
    events: Receiver<Event>,
    /// Tells the driver to start nothing new.
    stopped: Arc<AtomicBool>,
    office: Arc<dyn Office>,
    patience: Patience,
    pub(super) stage: Stage,
}

impl Watched {
    pub fn new(
        events: Receiver<Event>,
        stopped: Arc<AtomicBool>,
        office: Arc<dyn Office>,
        patience: Patience,
    ) -> Self {
        Self {
            events,
            stopped,
            office,
            patience,
            stage: Stage::Idle,
        }
    }

    /// Follows the driver until it is done, the job is cancelled or
    /// Office takes too long.
    pub fn follow(mut self, task: &Task, count: usize) -> Result<Made, Stop> {
        let mut deadline = Instant::now() + self.patience.start;
        loop {
            match self.hear() {
                Ok(Event::Starting(..)) => deadline = Instant::now() + self.patience.start,
                Ok(Event::Started(..)) => deadline = Instant::now() + self.patience.document,
                Ok(Event::Converting(done)) => {
                    task.progress_in(done, count, 0.0);
                    deadline = Instant::now() + self.patience.document;
                }
                Ok(Event::Finished(result)) => return result,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(Text::ConvertOfficeFailed.into());
                }
            }
            if let Err(stop) = task.check() {
                self.cancel(deadline);
                return Err(stop);
            }
            if Instant::now() >= deadline {
                self.give_up();
                return Err(Text::ConvertOfficeBusy.into());
            }
        }
    }

    /// The next thing the driver says, when it says it soon. Whatever is
    /// heard, here or while waiting for the end, keeps `stage` right: a
    /// start that went unheard would leave a hanging program running.
    fn hear(&mut self) -> Result<Event, RecvTimeoutError> {
        let event = self.events.recv_timeout(OFFICE_POLL)?;
        match &event {
            Event::Starting(program, before) => {
                self.stage = Stage::Starting(*program, before.clone());
            }
            Event::Started(program, process) => self.stage = Stage::Running(*program, *process),
            Event::Converting(_) | Event::Finished(_) => {}
        }
        Ok(event)
    }

    /// Waits for the driver to be done, and says whether it was in time.
    /// What the driver had said already is heard out first.
    pub(super) fn finishes_within(&mut self, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        loop {
            match self.hear() {
                Ok(Event::Finished(_)) | Err(RecvTimeoutError::Disconnected) => return true,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) if Instant::now() >= end => return false,
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// Stops an Office that hangs. It gets no more time.
    fn give_up(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        if !self.finishes_within(Duration::ZERO) {
            self.end();
        }
    }

    /// Stops an Office in the middle of its work. It gets a moment to
    /// finish what it is doing and to quit by itself, which it takes
    /// better than being ended.
    fn cancel(mut self, deadline: Instant) {
        self.stopped.store(true, Ordering::Relaxed);
        if self.finishes_within(self.patience.grace) {
            return;
        }
        if !matches!(self.stage, Stage::Starting(..)) {
            self.end();
            return;
        }
        // An Office that is ended while it starts takes that for a crash,
        // and asks the user about it the next time. The driver quits this
        // one as soon as it runs. Nobody has to wait for that, but one
        // that never gets there must not stay for ever.
        let _ = thread::Builder::new().spawn(move || {
            if !self.finishes_within(deadline.saturating_duration_since(Instant::now())) {
                self.end();
            }
        });
    }

    /// Ends the program that runs, or that is being started, when it is
    /// certain to be ours.
    ///
    /// One that is not keeps the driver until the user has answered it.
    /// Whatever it still makes then is thrown away: nobody is left to
    /// take it.
    fn end(&mut self) {
        let ours = match &self.stage {
            Stage::Idle => None,
            Stage::Starting(program, before) => {
                let now = self.office.running(*program);
                let process = begun(*program, before, &now).process;
                process.map(|process| (*program, process))
            }
            Stage::Running(program, process) => process.map(|process| (*program, process)),
        };
        let ended = ours.is_some_and(|(program, process)| self.office.end(program, process));
        if ended {
            // With its program gone the driver comes back at once, and
            // takes what it had not finished with it.
            self.finishes_within(self.patience.grace);
        }
    }
}
