//! One connection: a request in, its answer out.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use super::Shared;
use super::door::{self, SESSION_HEADER};
use super::link::Link;
use super::reply::{self, ALIVE, Reply};
use crate::hex;
use crate::mcp::rpc::{self, Incoming};
use crate::mcp::server::{PanelCall, Server, Settled, Step, Waiting};
use crate::phone::http::{Head, Limits, Method, Parsed, Status, parse_head};
use crate::platform::random;
use crate::theme::ai::MCP_LINE_MAX_BYTES;
use crate::theme::mcp_http as limits;

/// What clients recognise as the end of their session, so they start a
/// new one.
const SESSION_GONE: i64 = -32_001;

const READ: Limits = Limits {
    max_head_bytes: limits::HEAD_MAX_BYTES,
    max_line_bytes: limits::LINE_MAX_BYTES,
    max_headers: limits::HEADERS_MAX,
    max_body_bytes: MCP_LINE_MAX_BYTES as u64,
};

/// How an exchange ends.
enum End {
    Reply(Reply),
    /// The answer went out as a stream.
    Streamed,
    /// Nobody is there to answer.
    Gone,
}

pub(super) fn serve(shared: &Shared, mut link: Link) {
    let sent = match exchange(shared, &mut link) {
        End::Reply(reply) => {
            link.allow(limits::ANSWER_TIME);
            link.write_all(&reply.to_bytes()).is_some()
        }
        End::Streamed => true,
        End::Gone => false,
    };
    if sent {
        link.finish();
    }
}

fn exchange(shared: &Shared, link: &mut Link) -> End {
    let (head, body) = match receive(shared, link) {
        Ok(Some(request)) => request,
        Ok(None) => return End::Gone,
        Err(status) => return End::Reply(Reply::empty(status)),
    };
    if shared.is_stopped() {
        return End::Reply(Reply::empty(Status::Unavailable));
    }
    match head.method {
        Method::Delete => End::Reply(close(shared, &head)),
        _ => message(shared, link, &head, &body),
    }
}

/// Reads a request, and its content only after the head was let in. Nothing
/// when the client hung up or was too slow.
fn receive(shared: &Shared, link: &mut Link) -> Result<Option<(Head, Vec<u8>)>, Status> {
    let mut received = Vec::new();
    let mut chunk = [0_u8; 4096];
    let (head, body_start) = loop {
        let Some(count) = link.read(&mut chunk) else {
            return Ok(None);
        };
        received.extend_from_slice(&chunk[..count]);
        if let Parsed::Complete { head, body_start } = parse_head(&received, &READ)? {
            break (head, body_start);
        }
    };
    door::check(&head, shared.port, &shared.key())?;
    let wanted = head.content_length.unwrap_or(0);
    let wanted = usize::try_from(wanted).map_err(|_| Status::PayloadTooLarge)?;
    let mut body = received.split_off(body_start);
    while body.len() < wanted {
        let Some(count) = link.read(&mut chunk) else {
            return Ok(None);
        };
        body.extend_from_slice(&chunk[..count]);
    }
    body.truncate(wanted);
    Ok(Some((head, body)))
}

/// The client is done with its session.
fn close(shared: &Shared, head: &Head) -> Reply {
    let Some(name) = head.header(SESSION_HEADER) else {
        return Reply::empty(Status::BadRequest);
    };
    // Two steps, so the list is free again before the panel is called.
    let closed = shared.sessions().close(name);
    match closed {
        Some(goodbye) => {
            if let Some(goodbye) = goodbye {
                let _ = (shared.panel)(&goodbye);
            }
            Reply::empty(Status::Ok)
        }
        None => Reply::empty(Status::NotFound),
    }
}

fn message(shared: &Shared, link: &mut Link, head: &Head, body: &[u8]) -> End {
    let refuse =
        |status, id, code, why: &str| End::Reply(Reply::json(status, rpc::error(id, code, why)));
    let Ok(text) = std::str::from_utf8(body) else {
        let why = "The message is not UTF-8.";
        return refuse(Status::BadRequest, None, rpc::PARSE_ERROR, why);
    };
    let id = match rpc::read(text) {
        Incoming::Invalid { id, code, message } => {
            return refuse(Status::BadRequest, id.as_ref(), code, message);
        }
        Incoming::Request { method, .. } if method == "initialize" => {
            return End::Reply(hello(shared, text));
        }
        Incoming::Request { id, .. } => Some(id),
        Incoming::Notification { .. } | Incoming::Ignored => None,
    };
    let Some(name) = head.header(SESSION_HEADER) else {
        let why = "Send initialize first.";
        return refuse(Status::BadRequest, id.as_ref(), rpc::NOT_INITIALIZED, why);
    };
    let heard = shared.sessions().hear(name, text);
    match heard {
        None => refuse(
            Status::NotFound,
            id.as_ref(),
            SESSION_GONE,
            "Session not found",
        ),
        Some(Step::Silent | Step::Cancelled(_)) => End::Reply(Reply::empty(Status::Accepted)),
        Some(Step::Reply(line)) => End::Reply(Reply::json(Status::Ok, line)),
        Some(Step::Call(call)) => ask(shared, link, name, call, door::takes_events(head)),
    }
}

/// A client says who it is, and gets a name of its own.
fn hello(shared: &Shared, text: &str) -> Reply {
    static CLIENTS: AtomicU64 = AtomicU64::new(1);
    let number = CLIENTS.fetch_add(1, Ordering::Relaxed);
    // The folder a tool works in does not travel over this way.
    let mut server = Server::new(format!("http-{number}"), String::new());
    let Step::Reply(line) = server.handle_line(text) else {
        return Reply::empty(Status::BadRequest);
    };
    if server.goodbye().is_none() {
        // The hello made no sense, and the line says why.
        return Reply::json(Status::Ok, line);
    }
    let mut bytes = [0_u8; limits::SESSION_BYTES];
    if random::fill(&mut bytes).is_err() {
        return Reply::empty(Status::ServerError);
    }
    let name = hex::encode(&bytes);
    let left = shared.sessions().open(name.clone(), server);
    if let Some(goodbye) = left {
        let _ = (shared.panel)(&goodbye);
    }
    Reply::json(Status::Ok, line).named(name)
}

fn ask(shared: &Shared, link: &mut Link, name: &str, call: PanelCall, events: bool) -> End {
    let answer = (shared.panel)(call.request());
    let mut waiting = match call.settle(answer, shared.now_ms()) {
        Settled::Reply(line) => return End::Reply(Reply::json(Status::Ok, line)),
        Settled::Wait(waiting) => waiting,
    };
    let number = shared.sessions().wait(name, waiting.id().clone());
    let line = number.and_then(|number| {
        let line = until_answered(shared, link, &mut waiting, number, events);
        shared.sessions().end_wait(number);
        line
    });
    match line {
        None => {
            // Nobody can hear the answer any more, so nobody is asked.
            let _ = (shared.panel)(&waiting.withdraw());
            End::Gone
        }
        Some(line) if events => {
            link.allow(limits::ANSWER_TIME);
            match link.write_all(reply::event(&line).as_bytes()) {
                Some(()) => End::Streamed,
                None => End::Gone,
            }
        }
        Some(line) => End::Reply(Reply::json(Status::Ok, line)),
    }
}

/// Waits for the user. Nothing when the client hung up, took its question
/// back or was sent away.
fn until_answered(
    shared: &Shared,
    link: &mut Link,
    waiting: &mut Waiting,
    number: u64,
    events: bool,
) -> Option<String> {
    link.allow(limits::ANSWER_TIME);
    if events {
        link.write_all(reply::stream_head().as_bytes())?;
    }
    let mut said = Instant::now();
    loop {
        if !link.is_there_after(shared.times.poll)
            || shared.is_stopped()
            || !shared.sessions().is_wanted(number)
        {
            return None;
        }
        let answer = (shared.panel)(&waiting.poll());
        if let Some(ended) = waiting.heard(answer, shared.now_ms()) {
            if ended.withdraw {
                let _ = (shared.panel)(&waiting.withdraw());
            }
            return Some(ended.reply);
        }
        if events && said.elapsed() >= shared.times.alive {
            said = Instant::now();
            link.allow(limits::ANSWER_TIME);
            link.write_all(ALIVE.as_bytes())?;
        }
    }
}
