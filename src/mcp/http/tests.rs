//! The endpoint over a real socket on this PC, with a panel in memory.

mod protocol;
mod refusals;

use std::io::Read;

use super::*;
use crate::ai::hub::Hub;
use crate::ai::service::{self, WidgetHost};
use crate::json::{self, Value};

const HELLO: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"claude-code","version":"2"}}}"#;
const ASK: &str = r#"{"jsonrpc":"2.0","id":"q1","method":"tools/call","params":{"name":"ask_user","arguments":{"question":"Doorgaan?","options":["Ja","Nee"],"timeout_seconds":30}}}"#;
const PING: &str = r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#;
const BOTH: &str = "application/json, text/event-stream";
/// For what must happen. Running out only ends a test that hangs.
const LONG: Duration = Duration::from_secs(120);

struct NoWidgets;

impl WidgetHost for NoWidgets {
    fn set(&mut self, _id: &str, _widget: &Value) -> Result<(), String> {
        Err("No widgets here.".to_owned())
    }

    fn remove(&mut self, _id: &str) -> bool {
        false
    }

    fn list(&self) -> Vec<String> {
        Vec::new()
    }
}

/// The real hub, and every request that came in.
#[derive(Default)]
struct Desk {
    hub: Hub,
    asked: Vec<Request>,
}

struct Fixture {
    server: Server,
    key: Key,
    desk: Arc<Mutex<Desk>>,
}

fn key() -> Key {
    Key::from_text(&"5a".repeat(32)).unwrap()
}

impl Fixture {
    fn start() -> Self {
        Self::with_request_time(LONG)
    }

    fn with_request_time(request: Duration) -> Self {
        let desk = Arc::new(Mutex::new(Desk::default()));
        let theirs = Arc::clone(&desk);
        let panel: Panel = Arc::new(move |request: &Request| {
            let mut desk = theirs.lock().unwrap();
            desk.asked.push(request.clone());
            Ok(service::handle(
                &mut desk.hub,
                &mut NoWidgets,
                request.clone(),
                0,
            ))
        });
        let times = Times {
            request,
            poll: Duration::from_millis(5),
            alive: Duration::from_millis(20),
        };
        let server = Server::start_with(listen(0).unwrap(), key(), panel, times).unwrap();
        Self {
            server,
            key: key(),
            desk,
        }
    }

    fn connect(&self) -> TcpStream {
        TcpStream::connect((Ipv4Addr::LOCALHOST, self.server.port())).unwrap()
    }

    /// Sends bytes as they are and reads until the server closes.
    fn raw(&self, bytes: &[u8]) -> Answer {
        let mut stream = self.connect();
        // A refusal may come before everything was sent.
        let _ = stream.write_all(bytes);
        Answer::read(&mut stream)
    }

    /// A request as a client writes it, with the key.
    fn request(&self, method: &str, headers: &[String], body: &str) -> Vec<u8> {
        let mut text = format!(
            "{method} /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: {}\r\n",
            self.server.port(),
            self.key.bearer()
        );
        for header in headers {
            text.push_str(&format!("{header}\r\n"));
        }
        if method == "POST" {
            text.push_str("Content-Type: application/json\r\n");
            text.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        text.push_str(&format!("\r\n{body}"));
        text.into_bytes()
    }

    /// The bytes of a message in the session `name`.
    fn in_session(&self, name: &str, accept: &str, body: &str) -> Vec<u8> {
        let headers = [
            format!("Mcp-Session-Id: {name}"),
            "MCP-Protocol-Version: 2025-11-25".to_owned(),
            format!("Accept: {accept}"),
        ];
        self.request("POST", &headers, body)
    }

    fn post(&self, name: &str, body: &str) -> Answer {
        self.raw(&self.in_session(name, BOTH, body))
    }

    /// Says hello and gives the name of the session.
    fn hello(&self) -> String {
        let answer = self.raw(&self.request("POST", &[], HELLO));
        assert_eq!(answer.status, 200);
        answer.header("Mcp-Session-Id").unwrap()
    }

    fn kinds(&self) -> Vec<&'static str> {
        let desk = self.desk.lock().unwrap();
        let mut kinds: Vec<_> = desk
            .asked
            .iter()
            .map(|request| match request {
                Request::Notify { .. } => "notify",
                Request::Ask { .. } => "ask",
                Request::Outcome { .. } => "outcome",
                Request::Withdraw { .. } => "withdraw",
                Request::Bye { .. } => "bye",
                _ => "other",
            })
            .collect();
        kinds.dedup();
        kinds
    }

    fn wait_for(&self, kind: &str) {
        let started = Instant::now();
        while !self.kinds().contains(&kind) {
            assert!(started.elapsed() < LONG, "{kind} never came");
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// The user picks the first answer of the only question.
    fn answer(&self) {
        self.wait_for("outcome");
        let mut desk = self.desk.lock().unwrap();
        let question = desk.hub.questions(0)[0].id;
        desk.hub.answer(question, 0, 0).unwrap();
    }
}

#[derive(Debug)]
struct Answer {
    status: u16,
    head: String,
    body: String,
}

impl Answer {
    fn read(stream: &mut TcpStream) -> Self {
        let mut bytes = Vec::new();
        // What came before a reset still counts.
        let _ = stream.read_to_end(&mut bytes);
        let text = String::from_utf8(bytes).unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
        let status = head.split(' ').nth(1).and_then(|code| code.parse().ok());
        Self {
            status: status.unwrap_or(0),
            head: head.to_owned(),
            body: body.to_owned(),
        }
    }

    fn header(&self, name: &str) -> Option<String> {
        self.head
            .lines()
            .filter_map(|line| line.split_once(": "))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_owned())
    }

    fn json(&self) -> Value {
        json::parse(&self.body).unwrap()
    }

    /// The messages in a stream of events.
    fn events(&self) -> Vec<Value> {
        self.body
            .lines()
            .filter_map(|line| line.strip_prefix("data: "))
            .map(|data| json::parse(data).unwrap())
            .collect()
    }
}

fn text_of(reply: &Value) -> &str {
    reply
        .lookup("result.content.0.text")
        .and_then(Value::as_str)
        .unwrap()
}
