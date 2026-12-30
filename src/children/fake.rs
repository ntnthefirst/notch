//! Programs that only pretend to run, for tests and for the test profile.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::{Children, Command, Failure, Output};

/// What a program does when it is run, in place of the real one.
type Part = Box<dyn Fn(&Command) -> Result<Output, Failure> + Send>;

#[derive(Default)]
struct State {
    answers: VecDeque<Result<Output, Failure>>,
    part: Option<Part>,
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
    /// after the last one plays the part it was given, or ends well and
    /// writes nothing.
    pub fn answer(&self, answer: Result<Output, Failure>) {
        self.state().answers.push_back(answer);
    }

    /// Gives every program a part to play, such as writing the file the
    /// real one would write.
    pub fn plays(&self, part: impl Fn(&Command) -> Result<Output, Failure> + Send + 'static) {
        self.state().part = Some(Box::new(part));
    }

    /// Every program that was to be run, in order.
    pub fn asked(&self) -> Vec<Command> {
        self.state().asked.clone()
    }
}

/// A program that ended with this code and wrote nothing.
pub fn ended(code: u32) -> Output {
    Output {
        code,
        stdout: Vec::new(),
        stderr: Vec::new(),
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
        let mut state = self.state();
        if let Some(answer) = state.answers.pop_front() {
            return answer;
        }
        match &state.part {
            Some(part) => part(command),
            None => Ok(ended(0)),
        }
    }
}
