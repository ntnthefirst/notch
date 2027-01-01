//! What is in a message: its parts and the encodings they came in. A
//! message can end anywhere, since only its start is fetched, and
//! whatever is broken in it is read as far as it goes.

mod encoding;
mod words;

pub use encoding::to_base64;
pub use words::header_text;

use super::charset;
use crate::theme::mail::{MAX_FILES, MAX_HEADER_CHARS, MAX_PARTS, MAX_PARTS_DEPTH};

/// The text of a message, as it was sent.
#[derive(Default)]
pub struct Found {
    pub plain: String,
    pub html: String,
    /// The names of the files that came with it, as far as they are known.
    pub files: Vec<String>,
}

/// Looks for the text in a whole message.
pub fn read(message: &[u8]) -> Found {
    let mut found = Found::default();
    let mut left = MAX_PARTS;
    part(message, 0, &mut left, &mut found);
    found
}

/// The value of a header with what stands behind it, such as
/// `text/plain; charset=utf-8`.
struct Value {
    /// In small letters.
    first: String,
    rest: Vec<(String, String)>,
}

impl Value {
    fn read(text: &str) -> Self {
        let mut parts = split_outside_quotes(text).into_iter();
        let first = parts.next().unwrap_or_default();
        let rest = parts.filter_map(|part| {
            let (name, value) = part.split_once('=')?;
            let value = value.trim().trim_matches('"').replace('\\', "");
            Some((name.trim().to_ascii_lowercase(), value))
        });
        Self {
            first: first.trim().to_ascii_lowercase(),
            rest: rest.collect(),
        }
    }

    fn get(&self, name: &str) -> &str {
        let found = self.rest.iter().find(|(known, _)| known == name);
        found.map_or("", |(_, value)| value)
    }

    /// The name of a file, which has two ways to be written.
    fn file(&self, name: &str) -> String {
        let plain = self.get(name);
        if !plain.is_empty() {
            return header_text(plain.as_bytes(), MAX_HEADER_CHARS);
        }
        let extended = self.get(&format!("{name}*"));
        let mut pieces = extended.splitn(3, '\'');
        match (pieces.next(), pieces.next(), pieces.next()) {
            (Some(set), Some(_), Some(text)) => {
                charset::decode(set, &encoding::from_escapes(text.as_bytes(), b'%', false))
            }
            _ => String::new(),
        }
    }
}

/// The pieces between the semicolons, except those inside quotes.
fn split_outside_quotes(text: &str) -> Vec<&str> {
    let mut quoted = false;
    let apart = |letter: char| {
        quoted ^= letter == '"';
        letter == ';' && !quoted
    };
    text.split(apart).collect()
}

/// Reads one part: the message itself, or something inside it.
fn part(raw: &[u8], depth: usize, left: &mut usize, found: &mut Found) {
    if *left == 0 || depth > MAX_PARTS_DEPTH {
        return;
    }
    *left -= 1;
    let (head, body) = halves(raw);
    let kind = Value::read(&header(head, "content-type"));
    let place = Value::read(&header(head, "content-disposition"));
    if kind.first.starts_with("multipart/") {
        let boundary = kind.get("boundary");
        if !boundary.is_empty() {
            for inner in between(body, boundary.as_bytes()) {
                part(inner, depth + 1, left, found);
            }
        }
        return;
    }
    let text = kind.first.is_empty() || kind.first == "text/plain";
    let html = kind.first == "text/html";
    let name = [place.file("filename"), kind.file("name")];
    let name = name.into_iter().find(|name| !name.is_empty());
    if place.first == "attachment" || !(text || html) {
        // A picture inside the text is no file to the reader.
        let inline = place.first == "inline" || !header(head, "content-id").is_empty();
        let listed = !inline || place.first == "attachment";
        if listed && found.files.len() < MAX_FILES {
            found.files.extend(name);
        }
        return;
    }
    let bytes = encoding::decode(&header(head, "content-transfer-encoding"), body);
    let words = charset::decode(kind.get("charset"), &bytes);
    let into = if html {
        &mut found.html
    } else {
        &mut found.plain
    };
    if !into.is_empty() {
        into.push_str("\n\n");
    }
    into.push_str(&words);
}

/// The headers and what follows the empty line after them.
fn halves(raw: &[u8]) -> (&[u8], &[u8]) {
    let mut at = 0;
    while at < raw.len() {
        let end = raw[at..].iter().position(|byte| *byte == b'\n');
        let end = end.map_or(raw.len(), |end| at + end + 1);
        if raw[at..end].trim_ascii().is_empty() {
            return (&raw[..at], &raw[end..]);
        }
        at = end;
    }
    (raw, &[])
}

/// The value of the header `name`, on one line. Empty when there is none.
fn header(head: &[u8], name: &str) -> String {
    let mut value: Option<String> = None;
    for line in head.split(|byte| *byte == b'\n') {
        let goes_on = matches!(line.first(), Some(b' ' | b'\t'));
        let line = String::from_utf8_lossy(line);
        match &mut value {
            Some(value) if goes_on => {
                value.push(' ');
                value.push_str(line.trim());
            }
            Some(_) => break,
            None => {
                let named = line.split_once(':');
                let named = named.filter(|(known, _)| known.trim().eq_ignore_ascii_case(name));
                value = named.map(|(_, value)| value.trim().to_owned());
            }
        }
    }
    value.unwrap_or_default()
}

/// The parts between the lines with this boundary. The last one counts
/// too when the message was cut off.
fn between<'a>(body: &'a [u8], boundary: &[u8]) -> Vec<&'a [u8]> {
    let mut parts = Vec::new();
    let mut start: Option<usize> = None;
    let mut at = 0;
    while at < body.len() && parts.len() < MAX_PARTS {
        let end = body[at..].iter().position(|byte| *byte == b'\n');
        let end = end.map_or(body.len(), |end| at + end + 1);
        let line = body[at..end].trim_ascii_end();
        let marker = line.strip_prefix(b"--");
        if let Some(after) = marker.and_then(|line| line.strip_prefix(boundary)) {
            if after.is_empty() || after == b"--" {
                parts.extend(start.map(|start| &body[start..at]));
                start = Some(end);
            }
            if after == b"--" {
                return parts;
            }
        }
        at = end;
    }
    parts.extend(start.map(|start| &body[start..]));
    parts
}

#[cfg(test)]
mod tests;
