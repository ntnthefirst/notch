//! Screens that exist only in memory, for tests and for the test profile.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::Dimmer;
use crate::system::brightness::{Percent, Refusal, Screen};

/// One thing that was asked of the fake, in the order it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Refresh,
    Reconnect,
    Set(usize, Percent),
}

#[derive(Default)]
struct State {
    screens: Vec<Screen>,
    fails: bool,
    calls: Vec<Call>,
}

/// A handle to the fake. Clones share the same screens, so a test keeps
/// one while the code under test owns the other. It starts without any.
#[derive(Clone, Default)]
pub struct FakeDimmer {
    state: Arc<Mutex<State>>,
}

impl FakeDimmer {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The screens that are connected, as they stand.
    pub fn put(&self, screens: Vec<Screen>) {
        self.state().screens = screens;
    }

    /// Whether a screen that can be dimmed turns down what it is told.
    pub fn fail(&self, fails: bool) {
        self.state().fails = fails;
    }

    pub fn calls(&self) -> Vec<Call> {
        self.state().calls.clone()
    }
}

impl Dimmer for FakeDimmer {
    fn screens(&mut self) -> Vec<Screen> {
        self.state().screens.clone()
    }

    fn refresh(&mut self) {
        self.state().calls.push(Call::Refresh);
    }

    fn reconnect(&mut self) {
        self.state().calls.push(Call::Reconnect);
    }

    fn set(&mut self, index: usize, wanted: Percent) -> Result<Percent, Refusal> {
        let mut state = self.state();
        state.calls.push(Call::Set(index, wanted));
        let fails = state.fails;
        let screen = state.screens.get_mut(index).ok_or(Refusal::NotSupported)?;
        screen.brightness?;
        if fails {
            return Err(Refusal::Failed);
        }
        screen.brightness = Ok(wanted);
        Ok(wanted)
    }
}
