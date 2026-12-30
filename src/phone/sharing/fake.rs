//! Sharing with this computer alone, for tests and for the test profile.
//! The server is the real one; only where it listens and where it saves
//! what it receives are not.

use std::cell::RefCell;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::{Config, Offered, OnEvent, Server, Sharing, StartError};

/// This computer, on any free port. Never reachable from outside it.
const HERE: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
const RECEIVE_FOLDER: &str = "received";

/// What a session was started with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    /// Where the app wanted received files to go.
    pub receive_folder: PathBuf,
    pub offered: Vec<Offered>,
    pub page_active: bool,
}

struct State {
    folder: PathBuf,
    started: Vec<Started>,
    failure: Option<StartError>,
}

/// A handle to the fake. Clones share one record, so a test keeps one
/// while the code under test owns the other.
#[derive(Clone)]
pub struct FakeSharing {
    state: Rc<RefCell<State>>,
}

impl FakeSharing {
    /// Keeps what a phone sends below `folder`, whatever the app asks for.
    pub fn new(folder: &Path) -> Self {
        Self {
            state: Rc::new(RefCell::new(State {
                folder: folder.join(RECEIVE_FOLDER),
                started: Vec::new(),
                failure: None,
            })),
        }
    }

    /// Where received files really go.
    pub fn receive_folder(&self) -> PathBuf {
        self.state.borrow().folder.clone()
    }

    /// Makes the next start fail this way.
    pub fn fail_next(&self, failure: StartError) {
        self.state.borrow_mut().failure = Some(failure);
    }

    /// Every session that was asked for, in order.
    pub fn started(&self) -> Vec<Started> {
        self.state.borrow().started.clone()
    }
}

impl Sharing for FakeSharing {
    fn start(
        &self,
        config: Config,
        offered: Vec<Offered>,
        on_event: OnEvent,
    ) -> Result<Server, StartError> {
        let folder = {
            let mut state = self.state.borrow_mut();
            state.started.push(Started {
                receive_folder: config.receive_folder.clone(),
                offered: offered.clone(),
                page_active: config.page_active,
            });
            if let Some(failure) = state.failure.take() {
                return Err(failure);
            }
            state.folder.clone()
        };
        let config = Config {
            receive_folder: folder,
            ..config
        };
        Server::start(HERE, config, offered, on_event)
    }
}
