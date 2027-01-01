//! The answers as bytes.

use crate::phone::http::Status;

/// Sent with every answer. There is no header that lets a web page read
/// it: no page has anything to do here.
const FIXED_HEADERS: &str = "Connection: close\r\n\
    Cache-Control: no-store\r\n\
    X-Content-Type-Options: nosniff\r\n";

/// What a client hears that waits for an answer: a comment, which the
/// stream of events leaves out.
pub(super) const ALIVE: &str = ": waiting\n\n";

pub(super) struct Reply {
    status: Status,
    /// One message, as JSON.
    body: Option<String>,
    /// The name a new client goes by from now on.
    session: Option<String>,
}

impl Reply {
    pub(super) const fn empty(status: Status) -> Self {
        Self {
            status,
            body: None,
            session: None,
        }
    }

    pub(super) const fn json(status: Status, body: String) -> Self {
        Self {
            status,
            body: Some(body),
            session: None,
        }
    }

    pub(super) fn named(mut self, session: String) -> Self {
        self.session = Some(session);
        self
    }

    pub(super) fn to_bytes(&self) -> Vec<u8> {
        let body = self.body.as_deref().unwrap_or_default();
        let mut text = start(self.status);
        match self.status {
            Status::MethodNotAllowed => text.push_str("Allow: POST, DELETE\r\n"),
            Status::Unauthorized => text.push_str("WWW-Authenticate: Bearer\r\n"),
            _ => {}
        }
        if let Some(session) = &self.session {
            text.push_str(&format!("Mcp-Session-Id: {session}\r\n"));
        }
        if self.body.is_some() {
            text.push_str("Content-Type: application/json\r\n");
        }
        text.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
        text.into_bytes()
    }
}

fn start(status: Status) -> String {
    let (code, reason) = (status.code(), status.reason());
    format!("HTTP/1.1 {code} {reason}\r\n{FIXED_HEADERS}")
}

/// The start of a stream of events. It ends with the connection.
pub(super) fn stream_head() -> String {
    format!(
        "{}Content-Type: text/event-stream\r\n\r\n{ALIVE}",
        start(Status::Ok)
    )
}

/// One message as an event. A message never holds a line break: the writer
/// escapes them.
pub(super) fn event(message: &str) -> String {
    format!("event: message\ndata: {message}\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(reply: &Reply) -> String {
        String::from_utf8(reply.to_bytes()).unwrap()
    }

    #[test]
    fn an_answer_says_how_long_it_is_and_closes() {
        let reply = Reply::json(Status::Ok, "{\"a\":\"\u{e9}\"}".to_owned());
        let text = text(&reply.named("abc".to_owned()));
        assert!(text.starts_with("HTTP/1.1 200 OK\r\nConnection: close\r\n"));
        assert!(text.contains("\r\nMcp-Session-Id: abc\r\n"));
        assert!(text.contains("\r\nContent-Type: application/json\r\n"));
        assert!(text.ends_with("\r\nContent-Length: 10\r\n\r\n{\"a\":\"\u{e9}\"}"));
        assert!(!text.to_lowercase().contains("access-control"));
    }

    #[test]
    fn a_refusal_has_no_content_and_says_what_is_missing() {
        let refusal = text(&Reply::empty(Status::Unauthorized));
        assert!(refusal.starts_with("HTTP/1.1 401 Unauthorized\r\n"));
        assert!(refusal.contains("\r\nWWW-Authenticate: Bearer\r\n"));
        assert!(refusal.ends_with("\r\nContent-Length: 0\r\n\r\n"));
        assert!(!refusal.contains("Content-Type: "));
        let refusal = text(&Reply::empty(Status::MethodNotAllowed));
        assert!(refusal.contains("\r\nAllow: POST, DELETE\r\n"));
    }

    #[test]
    fn a_stream_has_no_length_and_starts_with_a_sign_of_life() {
        let head = stream_head();
        assert!(head.contains("\r\nContent-Type: text/event-stream\r\n"));
        assert!(!head.contains("Content-Length"));
        assert!(head.ends_with("\r\n\r\n: waiting\n\n"));
        assert_eq!(event("{}"), "event: message\ndata: {}\n\n");
    }
}
