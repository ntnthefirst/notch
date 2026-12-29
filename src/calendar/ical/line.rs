//! The lines of a feed: unfolding, and splitting a line into its name,
//! parameters and value.

use crate::calendar::limits::MAX_LINE_BYTES;

const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

/// Reads logical lines out of a feed. A long line is written folded over
/// several physical lines, each continuation starting with a space or tab.
///
/// This works on bytes because some programs fold in the middle of a
/// character; the text only becomes valid again once the line is whole.
pub(super) struct Unfolder<'a> {
    rest: &'a [u8],
}

impl<'a> Unfolder<'a> {
    pub(super) fn new(feed: &'a [u8]) -> Self {
        Self {
            rest: feed.strip_prefix(BYTE_ORDER_MARK).unwrap_or(feed),
        }
    }

    /// Puts the next logical line in `line`, without its line ending.
    /// Returns `false` once the feed is used up. A line longer than
    /// [`MAX_LINE_BYTES`] comes back empty.
    pub(super) fn next_line(&mut self, line: &mut Vec<u8>) -> bool {
        line.clear();
        if self.rest.is_empty() {
            return false;
        }
        let mut too_long = false;
        loop {
            let (physical, rest) = split_line(self.rest);
            self.rest = rest;
            too_long = too_long || line.len() + physical.len() > MAX_LINE_BYTES;
            if !too_long {
                line.extend_from_slice(physical);
            }
            match self.rest.first() {
                Some(b' ' | b'\t') => self.rest = &self.rest[1..],
                _ => break,
            }
        }
        if too_long {
            line.clear();
        }
        true
    }
}

/// Splits off the first physical line. Feeds end their lines with CR LF,
/// but a lone LF or CR is common enough to accept.
fn split_line(bytes: &[u8]) -> (&[u8], &[u8]) {
    let Some(end) = bytes.iter().position(|byte| matches!(byte, b'\r' | b'\n')) else {
        return (bytes, &[]);
    };
    let ending = if bytes[end..].starts_with(b"\r\n") {
        2
    } else {
        1
    };
    (&bytes[..end], &bytes[end + ending..])
}

/// One line of a feed: `NAME;PARAMETER=value;...:VALUE`.
#[derive(Clone, Copy, Debug)]
pub(super) struct ContentLine<'a> {
    pub name: &'a str,
    /// Everything between the name and the value, starting with `;` when
    /// there are parameters.
    parameters: &'a str,
    pub value: &'a str,
}

impl<'a> ContentLine<'a> {
    /// Splits a line, or returns `None` for a line that is not of this
    /// shape.
    pub(super) fn parse(line: &'a str) -> Option<Self> {
        let name_end = line.find([';', ':'])?;
        let colon = name_end + find_unquoted(&line[name_end..], ':')?;
        let name = line[..name_end].trim();
        (!name.is_empty()).then_some(Self {
            name,
            parameters: &line[name_end..colon],
            value: &line[colon + 1..],
        })
    }

    pub(super) fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    /// The value of a parameter, without the quotes it may be written in.
    pub(super) fn parameter(&self, wanted: &str) -> Option<&'a str> {
        let mut rest = self.parameters;
        while let Some(parameter) = rest.strip_prefix(';') {
            let end = find_unquoted(parameter, ';').unwrap_or(parameter.len());
            if let Some((name, value)) = parameter[..end].split_once('=')
                && name.trim().eq_ignore_ascii_case(wanted)
            {
                return Some(value.trim().trim_matches('"'));
            }
            rest = &parameter[end..];
        }
        None
    }
}

/// The position of the first `wanted` that is not inside double quotes.
fn find_unquoted(text: &str, wanted: char) -> Option<usize> {
    let mut quoted = false;
    text.char_indices().find_map(|(index, character)| {
        if character == '"' {
            quoted = !quoted;
        }
        (character == wanted && !quoted).then_some(index)
    })
}
