//! Cuts a date or time into numbers, words and marks, and walks over them.

use super::words::{AFTERNOON, MORNING};

/// More digits than any part of a date or time has.
const MAX_DIGITS: usize = 9;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Token {
    Number {
        value: u32,
        digits: usize,
    },
    /// A run of letters, in lower case.
    Word(String),
    Mark(char),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Piece {
    token: Token,
    /// White space stands before this piece.
    spaced: bool,
}

/// Cuts one line of text into pieces. More lines are never a single date.
pub(super) fn scan(text: &str) -> Option<Vec<Piece>> {
    let lowered = text
        .to_lowercase()
        .replace("a.m.", MORNING)
        .replace("p.m.", AFTERNOON);
    let chars: Vec<char> = lowered.chars().collect();
    let mut pieces = Vec::new();
    let mut spaced = false;
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        if c == '\n' || c == '\r' {
            return None;
        }
        if c.is_whitespace() {
            spaced = true;
            at += 1;
            continue;
        }
        let run = |fits: fn(&char) -> bool| chars[at..].iter().take_while(|c| fits(c)).count();
        let (token, length) = if c.is_ascii_digit() {
            let length = run(char::is_ascii_digit);
            if length > MAX_DIGITS {
                return None;
            }
            let digits: String = chars[at..at + length].iter().collect();
            let value = digits.parse().ok()?;
            (
                Token::Number {
                    value,
                    digits: length,
                },
                length,
            )
        } else if c.is_alphabetic() {
            let length = run(|c| c.is_alphabetic());
            (Token::Word(chars[at..at + length].iter().collect()), length)
        } else {
            (Token::Mark(c), 1)
        };
        pieces.push(Piece { token, spaced });
        spaced = false;
        at += length;
    }
    Some(pieces)
}

/// A position in the pieces. Every method that takes a piece moves past it
/// only when it fits.
pub(super) struct Cursor<'a> {
    pieces: &'a [Piece],
    at: usize,
}

impl<'a> Cursor<'a> {
    pub(super) fn new(pieces: &'a [Piece]) -> Self {
        Self { pieces, at: 0 }
    }

    pub(super) fn done(&self) -> bool {
        self.at == self.pieces.len()
    }

    /// Runs `parse` and steps back to where it started when it fails.
    pub(super) fn attempt<T>(&mut self, parse: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let start = self.at;
        let found = parse(self);
        if found.is_none() {
            self.at = start;
        }
        found
    }

    fn take<T>(&mut self, joined: bool, read: impl FnOnce(&'a Token) -> Option<T>) -> Option<T> {
        let piece = self.pieces.get(self.at)?;
        if joined && piece.spaced {
            return None;
        }
        let found = read(&piece.token)?;
        self.at += 1;
        Some(found)
    }

    /// A number and how many digits it was written with.
    pub(super) fn number(&mut self) -> Option<(u32, usize)> {
        self.take(false, number)
    }

    /// A number with no white space before it.
    pub(super) fn joined_number(&mut self) -> Option<(u32, usize)> {
        self.take(true, number)
    }

    /// A number of exactly two digits, with no white space before it.
    pub(super) fn two_digits(&mut self) -> Option<u32> {
        self.take(true, |token| match number(token)? {
            (value, 2) => Some(value),
            _ => None,
        })
    }

    pub(super) fn word(&mut self) -> Option<&'a str> {
        self.take(false, word)
    }

    /// Moves past the next word when it is one of `words`.
    pub(super) fn word_in(&mut self, words: &[&str]) -> bool {
        self.take(false, |token| word(token).filter(|w| words.contains(w)))
            .is_some()
    }

    /// Like [`Self::word_in`], for a word with no white space before it.
    pub(super) fn joined_word_in(&mut self, words: &[&str]) -> bool {
        self.take(true, |token| word(token).filter(|w| words.contains(w)))
            .is_some()
    }

    pub(super) fn mark(&mut self, wanted: char) -> bool {
        self.take(false, |token| mark(token).filter(|&m| m == wanted))
            .is_some()
    }

    pub(super) fn joined_mark(&mut self, wanted: char) -> bool {
        self.take(true, |token| mark(token).filter(|&m| m == wanted))
            .is_some()
    }

    /// One of `marks`, with no white space before it.
    pub(super) fn joined_mark_in(&mut self, marks: &[char]) -> Option<char> {
        self.take(true, |token| mark(token).filter(|m| marks.contains(m)))
    }
}

fn number(token: &Token) -> Option<(u32, usize)> {
    match *token {
        Token::Number { value, digits } => Some((value, digits)),
        _ => None,
    }
}

fn word(token: &Token) -> Option<&str> {
    match token {
        Token::Word(word) => Some(word),
        _ => None,
    }
}

fn mark(token: &Token) -> Option<char> {
    match *token {
        Token::Mark(mark) => Some(mark),
        _ => None,
    }
}
