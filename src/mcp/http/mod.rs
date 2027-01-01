//! The MCP server at an address on this PC: streamable HTTP, as the 2025-11-25
//! revision of the protocol describes it, at `http://127.0.0.1:<port>/mcp`.
//!
//! One request per connection. A message is answered with one JSON object;
//! only a question that waits for the user is answered with a stream of
//! events, so the client sees that somebody is still there. There is no
//! stream for messages nobody asked for, and a broken stream is not taken up
//! again: whoever hangs up no longer waits for the answer.
//!
//! Nothing outside this PC can reach it, and without the key nobody gets
//! past the [`door`]. While it is quiet one thread sleeps until somebody
//! connects.

mod door;
pub mod key;
mod link;
mod reply;
mod serve;
mod sessions;

#[cfg(test)]
mod tests;

pub use door::PATH;
pub use key::Key;

use std::io::{self, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::ipc::{self, IpcError, Request, Response};
use crate::phone::http::Status;
use crate::profile::{Kind, Profile};
use crate::theme::ai::ASK_POLL_MS;
use crate::theme::mcp_http as limits;
use link::Link;
use reply::Reply;
use sessions::Sessions;

/// The way to the panel.
pub type Panel = Arc<dyn Fn(&Request) -> Result<Response, IpcError> + Send + Sync>;

/// What the endpoint needs to know of the instance it serves for.
#[derive(Clone)]
pub struct Gate {
    pub panel: Panel,
    /// The port asked for when none is remembered. Zero takes any.
    pub first_port: u16,
}

impl Gate {
    /// The gate of a profile. Only the user's own instance asks for the
    /// fixed port, so a test never stands in its way.
    pub fn of(profile: &Profile) -> Self {
        let endpoint = ipc::endpoint(profile);
        Self {
            panel: Arc::new(move |request: &Request| ipc::client::call(&endpoint, request)),
            first_port: match profile.kind() {
                Kind::User => limits::DEFAULT_PORT,
                #[cfg(feature = "dev")]
                Kind::Test => 0,
            },
        }
    }
}

/// The address of the endpoint, as the settings of a tool want it.
pub fn address(port: u16) -> String {
    format!("http://127.0.0.1:{port}{PATH}")
}

/// Takes `wanted` on this PC, or the first port after the default one that
/// is free. Zero takes any.
pub fn listen(wanted: u16) -> io::Result<TcpListener> {
    let bind = |port| TcpListener::bind((Ipv4Addr::LOCALHOST, port));
    bind(wanted).or_else(|taken| {
        (0..limits::PORTS_TRIED)
            .map(|step| limits::DEFAULT_PORT + step)
            .filter(|port| *port != wanted)
            .find_map(|port| bind(port).ok())
            .ok_or(taken)
    })
}

/// How long the steps of a conversation may take.
#[derive(Clone, Copy)]
struct Times {
    request: Duration,
    poll: Duration,
    alive: Duration,
}

/// What the connections have in common.
struct Shared {
    port: u16,
    key: Mutex<Key>,
    sessions: Mutex<Sessions>,
    panel: Panel,
    times: Times,
    started: Instant,
    stopped: AtomicBool,
    connections: AtomicUsize,
}

impl Shared {
    fn sessions(&self) -> MutexGuard<'_, Sessions> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn key(&self) -> Key {
        let key = self.key.lock().unwrap_or_else(PoisonError::into_inner);
        key.clone()
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Everybody leaves. The panel hears it from a thread of its own, for
    /// the panel may be the one that waits for this.
    fn say_goodbye(self: &Arc<Self>) {
        let goodbyes = self.sessions().close_all();
        if goodbyes.is_empty() {
            return;
        }
        let shared = Arc::clone(self);
        let _ = named("notch-mcp-bye").spawn(move || {
            for goodbye in &goodbyes {
                let _ = (shared.panel)(goodbye);
            }
        });
    }
}

/// The endpoint. It listens until it is dropped.
pub struct Server {
    shared: Arc<Shared>,
    listening: Option<JoinHandle<()>>,
}

impl Server {
    pub fn start(listener: TcpListener, key: Key, panel: Panel) -> io::Result<Self> {
        let times = Times {
            request: limits::REQUEST_TIME,
            poll: Duration::from_millis(ASK_POLL_MS),
            alive: limits::ALIVE_EVERY,
        };
        Self::start_with(listener, key, panel, times)
    }

    fn start_with(listener: TcpListener, key: Key, panel: Panel, times: Times) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            port: listener.local_addr()?.port(),
            key: Mutex::new(key),
            sessions: Mutex::default(),
            panel,
            times,
            started: Instant::now(),
            stopped: AtomicBool::new(false),
            connections: AtomicUsize::new(0),
        });
        let theirs = Arc::clone(&shared);
        let listening = named("notch-mcp-http").spawn(move || accept(&listener, &theirs))?;
        Ok(Self {
            shared,
            listening: Some(listening),
        })
    }

    pub fn port(&self) -> u16 {
        self.shared.port
    }

    /// From now on only the new key opens. Whoever came in with the old one
    /// is out.
    pub fn change_key(&self, key: Key) {
        *self
            .shared
            .key
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = key;
        self.shared.say_goodbye();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Release);
        self.shared.say_goodbye();
        // The thread sleeps until somebody connects, so somebody does.
        let here = (Ipv4Addr::LOCALHOST, self.shared.port).into();
        let woken = TcpStream::connect_timeout(&here, limits::WAKE_TIME).is_ok();
        if let Some(listening) = self.listening.take()
            && woken
        {
            let _ = listening.join();
        }
    }
}

fn named(name: &str) -> thread::Builder {
    thread::Builder::new().name(name.to_owned())
}

fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    for stream in listener.incoming() {
        if shared.is_stopped() {
            return;
        }
        match stream {
            Ok(stream) => welcome(stream, shared),
            // Windows is out of something; trying again at once would only
            // keep the processor busy.
            Err(_) => thread::sleep(limits::ACCEPT_PAUSE),
        }
    }
}

/// A place among the connections, given back however its thread ends.
struct Place(Arc<Shared>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.connections.fetch_sub(1, Ordering::AcqRel);
    }
}

fn welcome(mut stream: TcpStream, shared: &Arc<Shared>) {
    let before = shared.connections.fetch_add(1, Ordering::AcqRel);
    let place = Place(Arc::clone(shared));
    if before >= limits::CONNECTIONS_MAX {
        // Small enough to go out without waiting for the client.
        let _ = stream.write_all(&Reply::empty(Status::Unavailable).to_bytes());
        return;
    }
    // Without a thread the connection closes, which is an answer too.
    let _ = named("notch-mcp-client").spawn(move || {
        if let Ok(link) = Link::new(stream, place.0.times.request) {
            serve::serve(&place.0, link);
        }
    });
}
