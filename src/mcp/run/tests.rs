use std::sync::mpsc::Sender;

use super::*;
use crate::ai::hub::{Hub, Outcome};
use crate::ai::service::{self, WidgetHost};
use crate::json::{self, Value};

const POLL: Duration = Duration::from_millis(2);
const INIT: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","clientInfo":{"name":"claude-code"}}}"#;
const ASK: &str = r#"{"jsonrpc":"2.0","id":"q1","method":"tools/call","params":{"name":"ask_user","arguments":{"question":"Doorgaan?","options":["Ja","Nee"],"timeout_seconds":30}}}"#;
const PING: &str = r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#;

fn server() -> Server {
    Server::new("mcp-test-1".to_owned(), r"C:\code\notch".to_owned())
}

/// Feeds `lines` to a server and gives back what it wrote, parsed. The
/// client hangs up after its last line.
fn converse(lines: &[&str], panel: &mut impl Panel) -> Vec<Value> {
    let (sender, receiver) = mpsc::channel();
    for line in lines {
        sender.send(Line::Message((*line).to_owned())).unwrap();
    }
    drop(sender);
    let mut out = Vec::new();
    serve(&receiver, &mut out, panel, server(), POLL, || 0);
    parsed(&out)
}

fn parsed(out: &[u8]) -> Vec<Value> {
    let text = std::str::from_utf8(out).unwrap();
    assert!(text.is_empty() || text.ends_with('\n'));
    text.lines()
        .map(|line| json::parse(line).unwrap())
        .collect()
}

fn text_of(reply: &Value) -> &str {
    reply
        .lookup("result.content.0.text")
        .and_then(Value::as_str)
        .unwrap()
}

fn id_of(reply: &Value) -> String {
    json::to_compact(reply.get("id").unwrap())
}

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

/// A panel in memory: the real hub behind the real request handler. It
/// keeps what it was asked, and the "user" answers a question once it has
/// been asked about `answer_after` times.
struct FakePanel {
    hub: Hub,
    asked: Vec<Request>,
    polls: u32,
    answer_after: Option<(u32, usize)>,
}

impl FakePanel {
    fn new(answer_after: Option<(u32, usize)>) -> Self {
        Self {
            hub: Hub::new(),
            asked: Vec::new(),
            polls: 0,
            answer_after,
        }
    }
}

impl Panel for FakePanel {
    fn call(&mut self, request: &Request) -> Result<Response, IpcError> {
        self.asked.push(request.clone());
        if let Request::Outcome { question, .. } = request {
            self.polls += 1;
            if let Some((after, option)) = self.answer_after
                && self.polls == after
            {
                self.hub.answer(*question, option, 0).unwrap();
            }
        }
        Ok(service::handle(
            &mut self.hub,
            &mut NoWidgets,
            request.clone(),
            0,
        ))
    }
}

fn kinds(asked: &[Request]) -> Vec<&'static str> {
    asked
        .iter()
        .map(|request| match request {
            Request::Notify { .. } => "notify",
            Request::Ask { .. } => "ask",
            Request::Outcome { .. } => "outcome",
            Request::Withdraw { .. } => "withdraw",
            Request::Bye { .. } => "bye",
            _ => "other",
        })
        .collect()
}

#[test]
fn a_whole_conversation_from_handshake_to_goodbye() {
    let mut panel = FakePanel::new(None);
    let notify = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"notify","arguments":{"title":"Build klaar"}}}"#;
    let initialized = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    let list = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
    let replies = converse(&[INIT, initialized, notify, list], &mut panel);
    assert_eq!(replies.len(), 3);
    assert_eq!(id_of(&replies[0]), "0");
    assert!(text_of(&replies[1]).starts_with("Shown as notice "));
    assert!(replies[2].lookup("result.tools.6.name").is_some());
    assert_eq!(panel.hub.notices(0).len(), 1);
    assert_eq!(kinds(&panel.asked), ["notify", "bye"]);
}

#[test]
fn without_a_panel_tools_fail_clearly_and_the_server_keeps_going() {
    let mut absent = |_: &Request| Err(IpcError::NoPanel);
    let notify = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"notify","arguments":{"title":"x"}}}"#;
    let replies = converse(&[INIT, notify, ASK, PING], &mut absent);
    assert_eq!(replies.len(), 4);
    for reply in &replies[1..3] {
        assert_eq!(
            text_of(reply),
            "Notch is not running. Start Notch and try again."
        );
        assert_eq!(reply.lookup("result.isError"), Some(&Value::Bool(true)));
    }
    assert_eq!(id_of(&replies[3]), "\"p\"");
}

#[test]
fn a_question_is_answered_once_the_user_picks() {
    let mut panel = FakePanel::new(Some((3, 1)));
    let (sender, receiver) = mpsc::channel();
    hold_open(&sender, &[INIT, ASK]);
    let mut out = Vec::new();
    let mut stopping = StopAfter::new(&mut out, 2, sender);
    serve(&receiver, &mut stopping, &mut panel, server(), POLL, || 0);
    let replies = parsed(&out);
    assert_eq!(id_of(&replies[1]), "\"q1\"");
    assert_eq!(text_of(&replies[1]), "The user chose option 2: \"Nee\".");
    assert_eq!(
        kinds(&panel.asked),
        ["ask", "outcome", "outcome", "outcome", "bye"]
    );
}

#[test]
fn other_requests_are_served_while_a_question_waits() {
    let mut panel = FakePanel::new(Some((4, 0)));
    let (sender, receiver) = mpsc::channel();
    hold_open(&sender, &[INIT, ASK, PING]);
    let mut out = Vec::new();
    let mut stopping = StopAfter::new(&mut out, 3, sender);
    serve(&receiver, &mut stopping, &mut panel, server(), POLL, || 0);
    let replies = parsed(&out);
    assert_eq!(id_of(&replies[1]), "\"p\"");
    assert_eq!(text_of(&replies[2]), "The user chose option 1: \"Ja\".");
}

#[test]
fn a_cancelled_question_is_withdrawn_and_gets_no_answer() {
    let mut panel = FakePanel::new(None);
    let cancel =
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"q1"}}"#;
    let replies = converse(&[INIT, ASK, cancel, PING], &mut panel);
    assert_eq!(replies.len(), 2);
    assert_eq!(id_of(&replies[1]), "\"p\"");
    assert!(panel.hub.questions(0).is_empty());
    let kinds = kinds(&panel.asked);
    assert_eq!(kinds.first(), Some(&"ask"));
    assert!(kinds.contains(&"withdraw"));
    assert_eq!(kinds.last(), Some(&"bye"));
}

#[test]
fn a_client_that_hangs_up_takes_its_open_question_along() {
    let mut panel = FakePanel::new(None);
    let replies = converse(&[INIT, ASK], &mut panel);
    assert_eq!(replies.len(), 1);
    assert!(panel.hub.questions(0).is_empty());
    assert!(panel.hub.sessions(0).is_empty());
    let kinds = kinds(&panel.asked);
    assert_eq!(&kinds[kinds.len() - 2..], ["withdraw", "bye"]);
}

#[test]
fn a_question_past_its_time_ends_as_no_answer_and_is_withdrawn() {
    // A panel that never closes the question by itself.
    let mut asked = Vec::new();
    let mut stuck = |request: &Request| {
        asked.push(request.clone());
        Ok(match request {
            Request::Ask { .. } => Response::Asked { question: 5 },
            Request::Outcome { .. } => Response::Outcome(Outcome::Pending),
            _ => Response::Done,
        })
    };
    let (sender, receiver) = mpsc::channel();
    hold_open(&sender, &[INIT, ASK]);
    let mut out = Vec::new();
    let mut stopping = StopAfter::new(&mut out, 2, sender);
    let started = Instant::now();
    // A clock on which a millisecond lasts a minute.
    let fast = || u64::try_from(started.elapsed().as_millis()).unwrap() * 60_000;
    serve(&receiver, &mut stopping, &mut stuck, server(), POLL, fast);
    let replies = parsed(&out);
    assert!(text_of(&replies[1]).starts_with("No answer: the user did not answer in time."));
    assert!(text_of(&replies[1]).contains("not consent"));
    assert!(kinds(&asked).contains(&"withdraw"));
}

#[test]
fn a_panel_that_goes_away_ends_the_wait_as_no_answer() {
    let mut polls = 0;
    let mut leaving = |request: &Request| match request {
        Request::Ask { .. } => Ok(Response::Asked { question: 5 }),
        Request::Outcome { .. } if polls < 2 => {
            polls += 1;
            Ok(Response::Outcome(Outcome::Pending))
        }
        _ => Err(IpcError::NoPanel),
    };
    let (sender, receiver) = mpsc::channel();
    hold_open(&sender, &[INIT, ASK]);
    let mut out = Vec::new();
    let mut stopping = StopAfter::new(&mut out, 2, sender);
    serve(&receiver, &mut stopping, &mut leaving, server(), POLL, || 0);
    let replies = parsed(&out);
    assert!(text_of(&replies[1]).starts_with("No answer: Notch no longer has the question."));
}

#[test]
fn lines_that_cannot_be_read_get_an_error_and_the_next_one_is_served() {
    let (sender, receiver) = mpsc::channel();
    sender.send(Line::TooLong).unwrap();
    sender.send(Line::Garbled).unwrap();
    sender.send(Line::Message("not json".to_owned())).unwrap();
    sender.send(Line::Message(PING.to_owned())).unwrap();
    drop(sender);
    let mut out = Vec::new();
    let mut unused = |_: &Request| Err(IpcError::NoPanel);
    serve(&receiver, &mut out, &mut unused, server(), POLL, || 0);
    let replies = parsed(&out);
    assert_eq!(replies.len(), 4);
    for reply in &replies[..3] {
        assert_eq!(
            reply.lookup("error.code").and_then(Value::as_i64),
            Some(-32700)
        );
        assert!(reply.get("id").is_some_and(Value::is_null));
    }
    assert_eq!(id_of(&replies[3]), "\"p\"");
}

#[test]
fn a_client_that_cannot_be_written_to_ends_the_server() {
    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let (sender, receiver) = mpsc::channel();
    // The sender stays open: only the failed write can end the loop.
    sender.send(Line::Message(INIT.to_owned())).unwrap();
    let mut panel = FakePanel::new(None);
    serve(&receiver, &mut Broken, &mut panel, server(), POLL, || 0);
    assert_eq!(kinds(&panel.asked), ["bye"]);
    drop(sender);
}

#[test]
fn no_answer_from_the_real_hub_reads_as_no_answer() {
    let mut panel = FakePanel::new(None);
    let mut out = Vec::new();
    let (sender, receiver) = mpsc::channel();
    hold_open(&sender, &[INIT, ASK]);
    let mut stopping = StopAfter::new(&mut out, 2, sender);
    // The user closes the question on the third time it is asked about.
    let mut dismissing = |request: &Request| {
        if matches!(request, Request::Outcome { .. }) && panel.polls == 2 {
            let question = panel.hub.questions(0)[0].id;
            assert!(panel.hub.dismiss_question(question, 0));
        }
        panel.call(request)
    };
    serve(
        &receiver,
        &mut stopping,
        &mut dismissing,
        server(),
        POLL,
        || 0,
    );
    let replies = parsed(&out);
    assert!(
        text_of(&replies[1])
            .starts_with("No answer: the user closed the question without answering.")
    );
    assert!(panel.hub.questions(0).is_empty());
}

/// Sends the lines without hanging up, the way a client does that waits
/// for its answer.
fn hold_open(sender: &Sender<Line>, lines: &[&str]) {
    for line in lines {
        sender.send(Line::Message((*line).to_owned())).unwrap();
    }
}

/// Writes through, and hangs up for the client once it got its answers.
struct StopAfter<'a> {
    out: &'a mut Vec<u8>,
    left: usize,
    client: Option<Sender<Line>>,
}

impl<'a> StopAfter<'a> {
    fn new(out: &'a mut Vec<u8>, replies: usize, client: Sender<Line>) -> Self {
        Self {
            out,
            left: replies,
            client: Some(client),
        }
    }
}

impl Write for StopAfter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.out.extend_from_slice(bytes);
        self.left = self
            .left
            .saturating_sub(bytes.iter().filter(|b| **b == b'\n').count());
        if self.left == 0 {
            self.client = None;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
