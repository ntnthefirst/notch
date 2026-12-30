//! Programs that only pretend to run, for tests and for the test profile.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::{Children, Command, Failure, Output};

#[derive(Default)]
struct State {
    answers: VecDeque<Result<Output, Failure>>,
    asked: Vec<Command>,
}

/// A handle to the fake. Clones share one script, so a test keeps one
/// while the code under test owns the other.
#[derive(Clone, Default)]
pub struct FakeChildren {
    state: Arc<Mutex<State>>,
}

impl FakeChildren {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds an answer to the end of the script. A program that is run
    /// after the last one ends well and writes nothing.
    pub fn answer(&self, answer: Result<Output, Failure>) {
        self.state().answers.push_back(answer);
    }

    /// Every program that was to be run, in order.
    pub fn asked(&self) -> Vec<Command> {
        self.state().asked.clone()
    }
}

impl Children for FakeChildren {
    fn run(
        &self,
        command: &Command,
        _timeout: Duration,
        cancel: &AtomicBool,
        tick: &mut dyn FnMut(),
    ) -> Result<Output, Failure> {
        self.state().asked.push(command.clone());
        tick();
        if cancel.load(Ordering::Relaxed) {
            return Err(Failure::Cancelled);
        }
        self.state().answers.pop_front().unwrap_or_else(|| {
            Ok(Output {
                code: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
        })
    }
}
