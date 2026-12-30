//! An opener that only writes down what it was asked, for tests and for
//! the test profile. Nothing starts and no page opens.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{Kind, NotOpened, Opener};
use crate::net::HttpsUrl;
use crate::notifications::OpenError;

/// Something that was opened.
#[derive(Clone, PartialEq, Eq)]
pub enum Opened {
    App(String),
    File(PathBuf),
    Link(String),
}

/// Without the name, the path or the link, as everywhere.
impl fmt::Debug for Opened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::App(_) => "App(..)",
            Self::File(_) => "File(..)",
            Self::Link(_) => "Link(..)",
        })
    }
}

#[derive(Default)]
struct State {
    opened: Vec<Opened>,
    asked: usize,
    failure: Option<OpenError>,
}

/// A handle to the fake. Clones share one record, so a test keeps one
/// while the code under test owns the other.
#[derive(Clone, Default)]
pub struct FakeOpener {
    state: Arc<Mutex<State>>,
}

impl FakeOpener {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes opening fail, until told otherwise.
    pub fn fail_with(&self, failure: Option<OpenError>) {
        self.state().failure = failure;
    }

    /// What was opened, in order.
    pub fn opened(&self) -> Vec<Opened> {
        self.state().opened.clone()
    }

    /// How often something was to be opened, whether or not it did.
    pub fn asked(&self) -> usize {
        self.state().asked
    }

    fn open(&self, kind: Kind, what: Opened) -> Result<(), NotOpened> {
        let mut state = self.state();
        state.asked += 1;
        if let Some(reason) = state.failure {
            return Err(NotOpened { kind, reason });
        }
        state.opened.push(what);
        Ok(())
    }
}

impl Opener for FakeOpener {
    fn app(&self, id: &str) -> Result<(), NotOpened> {
        self.open(Kind::App, Opened::App(id.to_owned()))
    }

    fn file(&self, path: &Path) -> Result<(), NotOpened> {
        self.open(Kind::File, Opened::File(path.to_owned()))
    }

    fn link(&self, url: &HttpsUrl) -> Result<(), NotOpened> {
        self.open(Kind::Link, Opened::Link(url.as_str().to_owned()))
    }
}
