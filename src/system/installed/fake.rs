//! Apps that are installed only in memory, for tests and for the test
//! profile.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{App, Installed, Unlisted};

struct State {
    apps: Result<Vec<App>, Unlisted>,
    lists: usize,
}

/// A handle to the fake. Clones share one list, so a test keeps one while
/// the code under test owns the other. It starts empty.
#[derive(Clone)]
pub struct FakeInstalled {
    state: Arc<Mutex<State>>,
}

impl Default for FakeInstalled {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                apps: Ok(Vec::new()),
                lists: 0,
            })),
        }
    }
}

impl FakeInstalled {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The apps from now on, or why they cannot be listed.
    pub fn put(&self, apps: Result<Vec<App>, Unlisted>) {
        self.state().apps = apps;
    }

    /// How often the list was asked for.
    pub fn lists(&self) -> usize {
        self.state().lists
    }
}

impl Installed for FakeInstalled {
    fn list(&self) -> Result<Vec<App>, Unlisted> {
        let mut state = self.state();
        state.lists += 1;
        state.apps.clone()
    }
}
