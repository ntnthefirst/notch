//! End-to-end tests: a real server and a plain TCP client. The server only
//! ever listens on the loopback address with a port Windows picks, so no
//! test is reachable from the network.
//!
//! No test depends on how fast the computer is. A test waits for what must
//! happen and is only out of patience when it hangs; none asks how long
//! something took. Where a short limit of the server is what is tested,
//! the test waits for the server to act on it.

mod exchange;
mod limits;

use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{Config, Offered, Server};
use crate::phone::session::{Event, Limits};
use crate::phone::token::Token;
use crate::platform::scratch::Scratch;
use crate::strings::Lang;

const LOOPBACK: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
/// How long a test waits for something that must happen. No computer is
/// this slow, however busy: running out only ends a test that hangs.
const PATIENCE: Duration = Duration::from_secs(120);

const KIB: usize = 1024;

/// Limits that no ordinary test runs into. The times are far beyond the
/// patience of the tests, so it is never one of these that ends a wait.
fn roomy() -> Limits {
    Limits {
        max_connections: 4,
        head_timeout: PATIENCE * 5,
        stall_timeout: PATIENCE * 5,
        idle_stop: PATIENCE * 30,
        max_file_bytes: (1024 * KIB) as u64,
        max_total_bytes: (1536 * KIB) as u64,
    }
}

/// Repeatable bytes that cover every value.
fn noise(len: usize, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

struct Response {
    status: u16,
    head: String,
    body: Vec<u8>,
}

impl Response {
    fn text(&self) -> String {
        String::from_utf8(self.body.clone()).unwrap()
    }
}

/// Reads until the server closes the connection, however that ends.
fn read_all(stream: &mut TcpStream) -> Vec<u8> {
    let mut received = Vec::new();
    let mut chunk = [0_u8; 16 * KIB];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return received,
            Ok(count) => received.extend_from_slice(&chunk[..count]),
        }
    }
}

/// The answer in these bytes, when they hold a whole response head.
fn try_parse(received: &[u8]) -> Option<Response> {
    let end = received
        .windows(4)
        .position(|window| window == b"\r\n\r\n")?;
    let head = String::from_utf8(received[..end].to_vec()).unwrap();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    Some(Response {
        status,
        head,
        body: received[end + 4..].to_vec(),
    })
}

fn parse(received: &[u8]) -> Response {
    try_parse(received).unwrap_or_else(|| panic!("no response head in {} bytes", received.len()))
}

/// A server with two offered files and an empty receive folder.
struct Fixture {
    events: Arc<Mutex<Vec<Event>>>,
    token: String,
    address: SocketAddr,
    server: Option<Server>,
    scratch: Scratch,
}

impl Fixture {
    fn start(tag: &str, limits: Limits) -> Self {
        let scratch = Scratch::new(tag);
        let offered_folder = scratch.path().join("offered");
        fs::create_dir(&offered_folder).unwrap();
        fs::write(offered_folder.join("hello.txt"), b"hello phone").unwrap();
        fs::write(offered_folder.join("big.bin"), noise(300 * KIB, 7)).unwrap();
        let offered = vec![
            Offered {
                name: "hello.txt".to_owned(),
                path: offered_folder.join("hello.txt"),
            },
            Offered {
                name: "Foto \u{e9}t\u{e9} \"1\".bin".to_owned(),
                path: offered_folder.join("big.bin"),
            },
        ];

        let token = Token::from_random(*b"end to end token");
        let config = Config {
            bind: LOOPBACK,
            token: token.clone(),
            receive_folder: scratch.path().join("received"),
            language: Lang::En,
            limits,
            page_active: true,
        };
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let server = Server::start(config, offered, move |event| {
            sink.lock().unwrap().push(event);
        })
        .unwrap();
        assert!(server.address().ip().is_loopback());
        Self {
            events,
            token: token.as_str().to_owned(),
            address: server.address(),
            server: Some(server),
            scratch,
        }
    }

    fn server(&self) -> &Server {
        self.server.as_ref().unwrap()
    }

    fn received_folder(&self) -> PathBuf {
        self.scratch.path().join("received")
    }

    /// Names in the receive folder, sorted.
    fn received_names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.received_folder())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().clone()
    }

    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect_timeout(&self.address, PATIENCE).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        stream.set_write_timeout(Some(PATIENCE)).unwrap();
        stream
    }

    /// Sends raw bytes and returns the whole answer.
    fn send(&self, request: &[u8]) -> Response {
        let mut stream = self.connect();
        // The server may answer and close before it has read everything.
        let _ = stream.write_all(request);
        parse(&read_all(&mut stream))
    }

    /// A `GET` for a path behind the token, with extra header lines.
    fn get_with(&self, path: &str, headers: &str) -> Response {
        let token = &self.token;
        let request = format!("GET /{token}{path} HTTP/1.1\r\nHost: test\r\n{headers}\r\n");
        self.send(request.as_bytes())
    }

    fn get(&self, path: &str) -> Response {
        self.get_with(path, "")
    }

    /// The status of a `GET`, or `None` when no answer came through: a
    /// client that is turned away while it is still sending may see the
    /// connection reset instead.
    fn status_of(&self, path: &str) -> Option<u16> {
        let token = &self.token;
        let request = format!("GET /{token}{path} HTTP/1.1\r\nHost: test\r\n\r\n");
        let mut stream = self.connect();
        let _ = stream.write_all(request.as_bytes());
        try_parse(&read_all(&mut stream)).map(|response| response.status)
    }

    /// The head of an upload with this query and stated length.
    fn upload_head(&self, query: &str, length: usize) -> Vec<u8> {
        let token = &self.token;
        format!(
            "POST /{token}/upload?{query} HTTP/1.1\r\nHost: test\r\nContent-Length: {length}\r\n\r\n"
        )
        .into_bytes()
    }

    fn upload(&self, query: &str, body: &[u8]) -> Response {
        let mut request = self.upload_head(query, body.len());
        request.extend_from_slice(body);
        self.send(&request)
    }
}

/// Waits until something is true, for things another thread does. It
/// fails only when the wait turns out to be a hang.
fn eventually(what: &str, check: impl Fn() -> bool) {
    let started = Instant::now();
    while !check() {
        assert!(started.elapsed() < PATIENCE, "never happened: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
