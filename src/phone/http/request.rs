//! The request head parser. It is fed whatever has arrived so far and says
//! whether that is a complete head, not yet one, or something to refuse.

use super::Status;
use crate::theme::phone::{MAX_FILE_BYTES, MAX_HEAD_BYTES, MAX_HEADERS, MAX_LINE_BYTES};

const HEAD_END: &[u8] = b"\r\n\r\n";
/// More digits than this cannot be a length we would accept, and fewer
/// always fit in 64 bits.
const MAX_LENGTH_DIGITS: usize = 19;
/// Methods that exist but have no use here.
const OTHER_METHODS: [&str; 6] = ["HEAD", "PUT", "OPTIONS", "PATCH", "TRACE", "CONNECT"];

/// Hard limits on what a client may send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_head_bytes: usize,
    pub max_line_bytes: usize,
    pub max_headers: usize,
    pub max_body_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_head_bytes: MAX_HEAD_BYTES,
            max_line_bytes: MAX_LINE_BYTES,
            max_headers: MAX_HEADERS,
            max_body_bytes: MAX_FILE_BYTES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
}

/// A request head that passed every check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub method: Method,
    /// Path and query, exactly as sent.
    pub target: String,
    /// Bytes of body that follow the head. Always set for a `Post`.
    pub content_length: Option<u64>,
    /// Names in lower case, values without surrounding blanks.
    headers: Vec<(String, String)>,
}

impl Head {
    /// The first header with this name, which is given in lower case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    /// More bytes are needed.
    Partial,
    /// The head is complete; the body starts at this offset in the input.
    Complete { head: Head, body_start: usize },
}

/// Parses the bytes received so far. Call it again with more bytes after
/// `Partial`; an error is final and names the status to answer with.
pub fn parse_head(received: &[u8], limits: &Limits) -> Result<Parsed, Status> {
    let end = received
        .windows(HEAD_END.len())
        .position(|window| window == HEAD_END);
    let head_len = end.unwrap_or(received.len());
    let over_limit = head_len + HEAD_END.len() > limits.max_head_bytes;
    let seen = &received[..head_len.min(limits.max_head_bytes)];

    // Browsers send nothing but printable ASCII in a head. Anything else,
    // such as the first bytes of a TLS handshake, is refused at once.
    let text = std::str::from_utf8(seen).map_err(|_| Status::BadRequest)?;
    if !text.bytes().all(is_head_byte) {
        return Err(Status::BadRequest);
    }
    let mut lines = text.split("\r\n").enumerate().peekable();
    while let Some((index, line)) = lines.next() {
        // At the very end of an unfinished head, a lone carriage return may
        // be the first half of a line break that is still on its way.
        let unfinished = end.is_none() && lines.peek().is_none();
        let line = line
            .strip_suffix('\r')
            .filter(|_| unfinished)
            .unwrap_or(line);
        // Any other stray line break is a way to smuggle a header past a
        // check.
        if line.contains(['\r', '\n']) {
            return Err(Status::BadRequest);
        }
        if line.len() > limits.max_line_bytes {
            let request_line = index == 0;
            return Err(if request_line {
                Status::UriTooLong
            } else {
                Status::HeadTooLarge
            });
        }
    }
    if over_limit {
        return Err(Status::HeadTooLarge);
    }
    let Some(end) = end else {
        return Ok(Parsed::Partial);
    };

    let mut lines = text.split("\r\n");
    let (method, target) = parse_request_line(lines.next().unwrap_or_default())?;
    let headers = parse_headers(lines, limits)?;
    let content_length = body_length(&headers, method, limits)?;
    let head = Head {
        method,
        target: target.to_owned(),
        content_length,
        headers,
    };
    Ok(Parsed::Complete {
        head,
        body_start: end + HEAD_END.len(),
    })
}

fn is_head_byte(byte: u8) -> bool {
    matches!(byte, b'\r' | b'\n' | b'\t' | 0x20..=0x7E)
}

/// The characters a header name may consist of.
fn is_token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

fn parse_request_line(line: &str) -> Result<(Method, &str), Status> {
    let mut parts = line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Status::BadRequest);
    };
    let method = match method {
        "GET" => Method::Get,
        "POST" => Method::Post,
        "DELETE" => Method::Delete,
        other if OTHER_METHODS.contains(&other) => return Err(Status::MethodNotAllowed),
        _ => return Err(Status::BadRequest),
    };
    if version != "HTTP/1.1" {
        let known = version.starts_with("HTTP/");
        return Err(if known {
            Status::VersionNotSupported
        } else {
            Status::BadRequest
        });
    }
    // Only the path form. A full link here is what a proxy request looks
    // like, and this is no proxy.
    let visible = target.bytes().all(|byte| byte.is_ascii_graphic());
    if !target.starts_with('/') || !visible {
        return Err(Status::BadRequest);
    }
    Ok((method, target))
}

fn parse_headers<'a>(
    lines: impl Iterator<Item = &'a str>,
    limits: &Limits,
) -> Result<Vec<(String, String)>, Status> {
    let mut headers = Vec::new();
    for line in lines {
        if headers.len() == limits.max_headers {
            return Err(Status::HeadTooLarge);
        }
        let (name, value) = line.split_once(':').ok_or(Status::BadRequest)?;
        // A name that starts with a blank would continue the line before
        // it, which no current client does.
        if name.is_empty() || !name.bytes().all(is_token_byte) {
            return Err(Status::BadRequest);
        }
        let value = value.trim_matches([' ', '\t']);
        headers.push((name.to_ascii_lowercase(), value.to_owned()));
    }
    Ok(headers)
}

/// Works out how much body follows, refusing every way of sending a body
/// other than a plain stated length.
fn body_length(
    headers: &[(String, String)],
    method: Method,
    limits: &Limits,
) -> Result<Option<u64>, Status> {
    let values = |name: &'static str| {
        headers
            .iter()
            .filter(move |(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    if values("host").count() != 1 {
        return Err(Status::BadRequest);
    }
    if values("transfer-encoding").next().is_some() {
        return Err(Status::NotImplemented);
    }
    if values("expect").next().is_some() {
        return Err(Status::ExpectationFailed);
    }

    let mut length = None;
    for value in values("content-length") {
        let digits = value.bytes().all(|byte| byte.is_ascii_digit());
        if value.is_empty() || value.len() > MAX_LENGTH_DIGITS || !digits {
            return Err(Status::BadRequest);
        }
        let parsed: u64 = value.parse().map_err(|_| Status::BadRequest)?;
        // Two lengths that disagree are how request smuggling starts.
        if length.is_some_and(|earlier| earlier != parsed) {
            return Err(Status::BadRequest);
        }
        length = Some(parsed);
    }
    match (method, length) {
        (Method::Get | Method::Delete, Some(1..)) => Err(Status::BadRequest),
        (Method::Post, None) => Err(Status::LengthRequired),
        (Method::Post, Some(bytes)) if bytes > limits.max_body_bytes => {
            Err(Status::PayloadTooLarge)
        }
        _ => Ok(length),
    }
}
