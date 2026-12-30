//! A desktop with one window in front, or none, that exists only in
//! memory. For tests and for the test profile.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{Front, FrontWindow, Unread, WindowId};

struct State {
    window: Option<FrontWindow>,
    selected: Result<Vec<PathBuf>, Unread>,
}

/// A handle to the fake. Clones share one desktop, so a test keeps one
/// while the code under test owns the other. It starts empty.
#[derive(Clone)]
pub struct FakeFront {
    state: Arc<Mutex<State>>,
}

impl Default for FakeFront {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                window: None,
                selected: Ok(Vec::new()),
            })),
        }
    }
}

impl FakeFront {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The window in front from now on. The message that tells the app is
    /// for the test to send to the service window.
    pub fn put(&self, window: Option<FrontWindow>) {
        self.state().window = window;
    }

    /// What is selected in the window in front, or why that cannot be
    /// read.
    pub fn select(&self, selected: Result<Vec<PathBuf>, Unread>) {
        self.state().selected = selected;
    }
}

impl Front for FakeFront {
    fn current(&self) -> Option<FrontWindow> {
        self.state().window.clone()
    }

    fn selected_files(&self, window: WindowId, most: usize) -> Result<Vec<PathBuf>, Unread> {
        let state = self.state();
        let mut selected = state.selected.clone()?;
        if state.window.as_ref().map(|front| front.window) != Some(window) {
            return Ok(Vec::new());
        }
        selected.truncate(most);
        Ok(selected)
    }
}
