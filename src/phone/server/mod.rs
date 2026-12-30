//! The listener for a sharing session. It runs on its own thread, hands each
//! connection to a short-lived thread, and leaves every decision to the
//! pure parts: the session says who may connect and for how long, the
//! parser and the routes say what a request means.

mod connection;
mod link;
mod transfer;

#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use self::link::Link;
use super::http;
use super::session::{Event, Limits, Session, StopReason};
use super::token::Token;
use crate::platform::sockets::wait_readable;
use crate::strings::{Lang, Text};
use crate::theme::phone::WAIT_SLICE;

/// What a sharing session needs to start.
#[derive(Debug)]
pub struct Config {
    pub token: Token,
    /// Where received files are saved. Created when it does not exist.
    /// Nothing is ever written outside it.
    pub receive_folder: PathBuf,
    /// Language of the page for a phone whose own language we do not speak.
    pub language: Lang,
    pub limits: Limits,
    /// Whether the page that shows the code is on screen right now.
    pub page_active: bool,
}

/// A file the phone may download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    /// The name the phone sees and saves under.
    pub name: String,
    pub path: PathBuf,
}

/// Why sharing did not start.
#[derive(Debug)]
pub enum StartError {
    /// The PC is on no network a phone could be on too.
    NoNetwork,
    /// Sharing only runs while its page is showing.
    PageNotActive,
    /// The folder for received files could not be made.
    Folder(io::Error),
    /// The address could not be listened on.
    Listen(io::Error),
}

impl StartError {
    /// The sentence to show for this failure.
    pub fn text(&self) -> Text {
        match self {
            Self::NoNetwork => Text::PhoneNoNetwork,
            Self::PageNotActive | Self::Listen(_) => Text::PhoneStartFailed,
            Self::Folder(_) => Text::PhoneFolderFailed,
        }
    }
}

struct State {
    session: Session,
    offered: Vec<Offered>,
}

/// What the listener and the connection threads have in common.
struct Shared {
    token: Token,
    folder: PathBuf,
    language: Lang,
    http: http::Limits,
    started: Instant,
    state: Mutex<State>,
    on_event: Box<dyn Fn(Event) + Send + Sync>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // The state stays consistent even if a thread died while holding it:
        // every change to it is a single step.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Does something with the session at the current time, then reports
    /// the events that caused, after the lock is released.
    fn session<R>(&self, action: impl FnOnce(&mut Session, Duration) -> R) -> R {
        let (result, events) = {
            let mut state = self.lock();
            let result = action(&mut state.session, self.started.elapsed());
            (result, state.session.take_events())
        };
        for event in events {
            (self.on_event)(event);
        }
        result
    }

    fn offered(&self) -> Vec<Offered> {
        self.lock().offered.clone()
    }
}

/// A running sharing session. Dropping it stops sharing and waits for its
/// threads to end.
pub struct Server {
    shared: Arc<Shared>,
    address: SocketAddr,
    listener: Option<JoinHandle<()>>,
}

impl Server {
    /// Starts listening on `bind`; port 0 lets Windows pick a free one. The
    /// app gets here through [`super::sharing`], which decides who can
    /// reach that address. `on_event` is called from the server's threads for
    /// every received or downloaded file and when sharing stops.
    pub(in crate::phone) fn start(
        bind: SocketAddr,
        config: Config,
        offered: Vec<Offered>,
        on_event: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Self, StartError> {
        let mut session = Session::new(config.limits);
        session
            .start(config.page_active, Duration::ZERO)
            .map_err(|_| StartError::PageNotActive)?;
        fs::create_dir_all(&config.receive_folder).map_err(StartError::Folder)?;
        let listener = TcpListener::bind(bind).map_err(StartError::Listen)?;
        // Accepting must never block: the listener thread also has to
        // notice a stop and the passing of time.
        listener.set_nonblocking(true).map_err(StartError::Listen)?;
        let address = listener.local_addr().map_err(StartError::Listen)?;

        let shared = Arc::new(Shared {
            token: config.token,
            folder: config.receive_folder,
            language: config.language,
            http: http::Limits {
                max_body_bytes: config.limits.max_file_bytes,
                ..http::Limits::default()
            },
            started: Instant::now(),
            state: Mutex::new(State { session, offered }),
            on_event: Box::new(on_event),
        });
        let for_thread = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("notch-phone".to_owned())
            .spawn(move || listen(&listener, &for_thread))
            .map_err(StartError::Listen)?;
        Ok(Self {
            shared,
            address,
            listener: Some(thread),
        })
    }

    /// The address and port the session listens on.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// The link a phone opens, which is what goes into the code.
    pub fn link(&self) -> String {
        format!("http://{}/{}/", self.address, self.shared.token.as_str())
    }

    /// Replaces the files the phone may download.
    pub fn offer(&self, files: Vec<Offered>) {
        self.shared.lock().offered = files;
    }

    pub fn is_running(&self) -> bool {
        self.shared.lock().session.is_running()
    }

    /// Stops sharing because its page is no longer showing. Returns at
    /// once; connections are cut within a moment.
    pub fn page_closed(&self) {
        self.shared
            .session(|session, _| session.stop(StopReason::PageClosed));
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.page_closed();
        if let Some(listener) = self.listener.take() {
            // The listener and its connection threads all notice the stop
            // within one short wait.
            let _ = listener.join();
        }
    }
}

/// The listener thread: accepts connections until the session stops.
fn listen(listener: &TcpListener, shared: &Arc<Shared>) {
    let mut handlers: Vec<JoinHandle<()>> = Vec::new();
    loop {
        let running = shared.session(|session, now| {
            session.tick(now);
            session.is_running()
        });
        if !running {
            break;
        }
        let (finished, busy): (Vec<_>, Vec<_>) =
            handlers.into_iter().partition(JoinHandle::is_finished);
        handlers = busy;
        for handler in finished {
            let _ = handler.join();
        }
        match wait_readable(listener, WAIT_SLICE) {
            Ok(false) => {}
            Ok(true) => match listener.accept() {
                Ok((stream, _)) => handlers.extend(admit(shared, stream)),
                // Gone again before it was accepted.
                Err(_) => thread::sleep(WAIT_SLICE),
            },
            // Never spin on a listener that is broken.
            Err(_) => thread::sleep(WAIT_SLICE),
        }
    }
    // The session has stopped, so every connection ends within a moment.
    for handler in handlers {
        let _ = handler.join();
    }
}

/// Gives a new connection its thread, when the session has room for it.
fn admit(shared: &Arc<Shared>, stream: TcpStream) -> Option<JoinHandle<()>> {
    // Every wait on the socket is a short one; see `link`.
    stream.set_nonblocking(true).ok()?;
    let Ok(id) = shared.session(|session, now| session.open(now)) else {
        connection::refuse(stream);
        return None;
    };
    // If the thread cannot start, dropping the link frees its place.
    let link = Link::new(Arc::clone(shared), id, stream);
    thread::Builder::new()
        .name("notch-phone-connection".to_owned())
        .spawn(move || connection::serve(link))
        .ok()
}
