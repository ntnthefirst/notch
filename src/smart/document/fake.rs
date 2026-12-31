//! An Office with one document, or none, that exists only in memory. For
//! tests and for the test profile.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{NoDocument, OpenDocument, Program};

#[derive(Default)]
struct State {
    file: Option<Result<PathBuf, NoDocument>>,
    asked: Vec<Program>,
}

/// A handle to the fake. Clones share one Office. It starts without a
/// document.
#[derive(Clone, Default)]
pub struct FakeDocument {
    state: Arc<Mutex<State>>,
}

impl FakeDocument {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The document that is open from now on, or why there is none.
    pub fn put(&self, file: Result<PathBuf, NoDocument>) {
        self.state().file = Some(file);
    }

    /// The programs that were asked, in order.
    pub fn asked(&self) -> Vec<Program> {
        self.state().asked.clone()
    }
}

impl OpenDocument for FakeDocument {
    fn find(&self, program: Program) -> Result<PathBuf, NoDocument> {
        let mut state = self.state();
        state.asked.push(program);
        state.file.clone().unwrap_or(Err(NoDocument::NotFound))
    }
}
