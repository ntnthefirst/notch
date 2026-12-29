//! Cuts a line into words, numbers and marks, and remembers where each
//! stands in the text.

use std::ops::Range;

/// Digits of the longest number a date or a time has: a year.
const MAX_DIGITS: usize = 4;
/// Marks that open something, so what follows them still starts fresh.
const OPENING: [char; 4] = ['(', '[', '"', '\''];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Word,
    /// A run of digits, with its value.
    Number(u32),
    /// One character that is neither a letter nor a digit.
    Mark(char),
    /// A run of digits too long to be part of a date or a time.
    LongNumber,
}

#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    /// Where it stands in the text, in bytes.
    start: usize,
    end: usize,
    /// A word in lower case; empty for anything else.
    lower: String,
    /// Nothing stands between this token and the one before it.
    glued: bool,
    /// A word written with a capital first.
    capital: bool,
}

/// A line of text as tokens. Positions past the end are allowed everywhere
/// and hold nothing.
pub(super) struct Line {
    tokens: Vec<Token>,
}

impl Line {
    pub(super) fn scan(text: &str) -> Self {
        let mut tokens: Vec<Token> = Vec::new();
        let mut rest = text.char_indices().peekable();
        while let Some((start, first)) = rest.next() {
            if first.is_whitespace() {
                continue;
            }
            let fits: fn(char) -> bool = if first.is_ascii_digit() {
                |character| character.is_ascii_digit()
            } else if first.is_alphabetic() {
                char::is_alphabetic
            } else {
                |_| false
            };
            let mut end = start + first.len_utf8();
            while let Some((at, next)) = rest.next_if(|(_, next)| fits(*next)) {
                end = at + next.len_utf8();
            }
            let piece = &text[start..end];
            let word = first.is_alphabetic();
            tokens.push(Token {
                kind: kind(piece, first),
                start,
                end,
                lower: if word {
                    piece.to_lowercase()
                } else {
                    String::new()
                },
                glued: tokens.last().is_some_and(|before| before.end == start),
                capital: first.is_uppercase(),
            });
        }
        Self { tokens }
    }

    pub(super) fn len(&self) -> usize {
        self.tokens.len()
    }

    pub(super) fn kind(&self, at: usize) -> Option<Kind> {
        self.tokens.get(at).map(|token| token.kind)
    }

    /// The word at a position, in lower case.
    pub(super) fn word(&self, at: usize) -> Option<&str> {
        let token = self.tokens.get(at)?;
        (token.kind == Kind::Word).then_some(token.lower.as_str())
    }

    pub(super) fn is_word(&self, at: usize, words: &[&str]) -> bool {
        self.word(at).is_some_and(|word| words.contains(&word))
    }

    pub(super) fn number(&self, at: usize) -> Option<u32> {
        match self.kind(at)? {
            Kind::Number(value) => Some(value),
            _ => None,
        }
    }

    /// How many digits the number at a position was written with; 0 when
    /// there is no number there.
    pub(super) fn digits(&self, at: usize) -> usize {
        match self.tokens.get(at) {
            Some(token) if matches!(token.kind, Kind::Number(_)) => token.end - token.start,
            _ => 0,
        }
    }

    pub(super) fn is_mark(&self, at: usize, marks: &[char]) -> bool {
        matches!(self.kind(at), Some(Kind::Mark(mark)) if marks.contains(&mark))
    }

    /// Whether the token at a position stands right against the one
    /// before it.
    pub(super) fn glued(&self, at: usize) -> bool {
        self.tokens.get(at).is_some_and(|token| token.glued)
    }

    /// Whether the word at a position starts with a capital.
    pub(super) fn capital(&self, at: usize) -> bool {
        self.tokens.get(at).is_some_and(|token| token.capital)
    }

    /// Whether something can start at a position: the token there is not
    /// the tail of something longer, as the `12` in `B12` is.
    pub(super) fn starts_fresh(&self, at: usize) -> bool {
        !self.glued(at)
            || at
                .checked_sub(1)
                .is_some_and(|before| self.is_mark(before, &OPENING))
    }

    /// Whether something can end before a position: no letter or digit
    /// goes on from there.
    pub(super) fn ends_clean(&self, at: usize) -> bool {
        !self.glued(at) || matches!(self.kind(at), Some(Kind::Mark(_)))
    }

    /// The bytes of the text that a run of tokens covers.
    pub(super) fn bytes(&self, tokens: Range<usize>) -> Range<usize> {
        match self.tokens.get(tokens) {
            Some([only]) => only.start..only.end,
            Some([first, .., last]) => first.start..last.end,
            _ => 0..0,
        }
    }
}

fn kind(piece: &str, first: char) -> Kind {
    if first.is_ascii_digit() {
        match piece.parse() {
            Ok(value) if piece.len() <= MAX_DIGITS => Kind::Number(value),
            _ => Kind::LongNumber,
        }
    } else if first.is_alphabetic() {
        Kind::Word
    } else {
        Kind::Mark(first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_cut_into_words_numbers_and_marks() {
        let line = Line::scan("Lunch 12u30, caf\u{e9} @Gent");
        let kinds: Vec<Kind> = (0..line.len()).filter_map(|at| line.kind(at)).collect();
        assert_eq!(
            kinds,
            [
                Kind::Word,
                Kind::Number(12),
                Kind::Word,
                Kind::Number(30),
                Kind::Mark(','),
                Kind::Word,
                Kind::Mark('@'),
                Kind::Word,
            ]
        );
        assert_eq!(line.word(0), Some("lunch"));
        assert_eq!(line.word(5), Some("caf\u{e9}"));
        assert_eq!(line.word(1), None);
        assert!(line.capital(0) && !line.capital(5) && line.capital(7));
    }

    #[test]
    fn tokens_know_what_they_stand_against() {
        let line = Line::scan("B12 (9u) 1,5");
        // B 12 ( 9 u ) 1 , 5
        assert!(line.glued(1) && !line.starts_fresh(1));
        assert!(line.glued(3) && line.starts_fresh(3));
        assert!(!line.glued(6) && line.starts_fresh(6));
        assert!(!line.starts_fresh(8));
        assert!(line.ends_clean(5) && !line.ends_clean(4));
        assert!(line.ends_clean(line.len()));
    }

    #[test]
    fn numbers_keep_their_digits_and_long_ones_mean_nothing() {
        let line = Line::scan("07 2026 123456789012");
        assert_eq!((line.number(0), line.digits(0)), (Some(7), 2));
        assert_eq!((line.number(1), line.digits(1)), (Some(2026), 4));
        assert_eq!((line.number(2), line.digits(2)), (None, 0));
        assert_eq!(line.kind(2), Some(Kind::LongNumber));
    }

    #[test]
    fn a_run_of_tokens_maps_back_to_the_text() {
        let text = "caf\u{e9} morgen 12u";
        let line = Line::scan(text);
        assert_eq!(&text[line.bytes(1..2)], "morgen");
        assert_eq!(&text[line.bytes(2..4)], "12u");
        assert_eq!(line.bytes(2..2), 0..0);
        assert_eq!(line.bytes(9..12), 0..0);
    }
}
