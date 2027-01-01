//! The text of a message as the page shows it: paragraphs, and after a
//! paragraph with links in it those links by themselves, each with the
//! server it leads to. So nobody is sent somewhere else than it says, and
//! nothing opens unless it is pressed.

#[cfg(test)]
mod tests;

use std::fmt;

use super::{html, mime};
use crate::net::{HttpsUrl, Purpose};
use crate::theme::mail::{
    LONG_PIECE, MAX_LINK_CHARS, MAX_LINKS, MAX_PIECES, MAX_TEXT_CHARS, WRAPPED_CHARS,
};

#[derive(Clone, PartialEq, Eq)]
pub enum Piece {
    /// A paragraph, with its line breaks.
    Text(String),
    Link {
        words: String,
        url: HttpsUrl,
    },
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Body {
    pub pieces: Vec<Piece>,
    /// The names of the files that came with it.
    pub files: Vec<String>,
    /// There is more in the message than is here.
    pub cut: bool,
}

/// Without what was written, which is not for logs.
impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Body({} pieces)", self.pieces.len())
    }
}

/// Reads a message as it was sent. `cut` says that it is only the start.
pub fn read(message: &[u8], cut: bool) -> Body {
    let found = mime::read(message);
    let mut writer = Writer::default();
    html::read(&found.html, &mut writer);
    writer.paragraph();
    if writer.pieces.is_empty() {
        plain(&found.plain, &mut writer);
    }
    Body {
        cut: cut || writer.full,
        pieces: writer.pieces,
        files: found.files,
    }
}

/// Whether a character has a place in text. Control characters have not,
/// nor those without a shape: they fill the top of advertisements, and
/// some turn the words after them around.
pub(super) fn shows(character: char) -> bool {
    !character.is_control()
        && !matches!(
            character,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}' | '\u{feff}'
        )
}

/// Collects text into paragraphs, within the limits.
#[derive(Default)]
pub(super) struct Writer {
    pieces: Vec<Piece>,
    text: String,
    links: Vec<(String, HttpsUrl)>,
    chars: usize,
    linked: usize,
    full: bool,
}

impl Writer {
    /// Adds a character, with any run of spaces as one.
    pub(super) fn letter(&mut self, character: char) {
        if character.is_whitespace() {
            if !self.text.is_empty() && !self.text.ends_with([' ', '\n']) {
                self.text.push(' ');
            }
        } else if self.chars >= MAX_TEXT_CHARS {
            self.full = true;
        } else if shows(character) {
            self.chars += 1;
            self.text.push(character);
        }
    }

    /// Goes to the next line, unless it is at the start of one.
    pub(super) fn line(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.skip();
        }
    }

    /// Goes to the next line. An empty line ends the paragraph.
    pub(super) fn skip(&mut self) {
        if self.text.ends_with('\n') {
            self.paragraph();
        } else if !self.text.is_empty() {
            self.text.truncate(self.text.trim_end().len());
            self.text.push('\n');
        }
    }

    /// The words between here and the end of the text, as a mark to hand
    /// to [`Writer::link`].
    pub(super) fn mark(&self) -> (usize, usize) {
        (self.pieces.len(), self.text.len())
    }

    /// Makes a link of what was written since `mark`, or of `other` when
    /// that was nothing.
    pub(super) fn link(&mut self, mark: (usize, usize), address: &str, other: &str) {
        let Ok(url) = HttpsUrl::parse(address.trim(), Purpose::Link) else {
            return;
        };
        let since = if mark.0 == self.pieces.len() {
            mark.1
        } else {
            0
        };
        let words = self.text.get(since..).unwrap_or_default();
        let words = if words.trim().is_empty() {
            other
        } else {
            words
        };
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        let words: String = words
            .chars()
            .filter(|c| shows(*c))
            .take(MAX_LINK_CHARS)
            .collect();
        let known = self.links.iter().any(|(_, known)| *known == url);
        if words.is_empty() || known || self.linked >= MAX_LINKS {
            return;
        }
        self.linked += 1;
        self.links.push((words, url));
    }

    /// Adds a paragraph, in pieces when it is a very long one.
    fn long(&mut self, text: &str) {
        let mut rest = text;
        while !rest.is_empty() {
            let (piece, after) = rest.split_at(break_at(rest, LONG_PIECE));
            self.pieces.push(Piece::Text(piece.to_owned()));
            rest = after.trim_start();
        }
    }

    /// Ends the paragraph. One that is only a link is only shown as one.
    pub(super) fn paragraph(&mut self) {
        let text = std::mem::take(&mut self.text);
        let text = text.trim();
        let links = std::mem::take(&mut self.links);
        if self.pieces.len() >= MAX_PIECES {
            self.full |= !text.is_empty();
            return;
        }
        let only_links = {
            let bare = text.trim_matches(['<', '>']);
            let bare: String = bare.split_whitespace().collect();
            let named = links.iter().flat_map(|(words, _)| words.split_whitespace());
            bare == named.collect::<String>()
        };
        if !text.is_empty() && !only_links {
            self.long(text);
        }
        let links = links.into_iter();
        self.pieces
            .extend(links.map(|(words, url)| Piece::Link { words, url }));
    }
}

/// Where to break a text of which at most `most` bytes fit: after a line,
/// or else after a word.
fn break_at(text: &str, most: usize) -> usize {
    if text.len() <= most {
        return text.len();
    }
    let whole = (0..=most).rev().find(|at| text.is_char_boundary(*at));
    let room = &text[..whole.unwrap_or(0)];
    let end = room.rfind('\n').or_else(|| room.rfind(' '));
    end.filter(|at| *at > 0).unwrap_or(room.len())
}

/// Reads plain text. Its lines were often broken to keep them short, and
/// those are joined again.
fn plain(text: &str, writer: &mut Writer) {
    let mut joins = false;
    for line in text.lines() {
        let line = line.trim_end();
        let words = line.trim_start();
        let own = words.starts_with(['>', '-', '*', '\u{2022}']) || words != line;
        if joins && !own {
            writer.letter(' ');
        } else {
            writer.line();
        }
        if words.is_empty() {
            writer.paragraph();
        }
        for word in words.split_inclusive(char::is_whitespace) {
            let mark = writer.mark();
            word.chars().for_each(|letter| writer.letter(letter));
            if let Some(at) = word.find("https://") {
                let address = word[at..].trim_end();
                let address = address.split(['<', '>', '"']).next().unwrap_or_default();
                let address =
                    address.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '\'']);
                writer.link((mark.0, usize::MAX), address, address);
            }
        }
        joins = line.chars().count() >= WRAPPED_CHARS;
    }
    writer.paragraph();
}
