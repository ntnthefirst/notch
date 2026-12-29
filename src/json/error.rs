//! What the parser reports when it cannot read a document.

use std::fmt;

/// What is wrong with the input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The input is longer than the limit.
    TooLarge,
    /// Arrays and objects are nested deeper than the limit.
    TooDeep,
    /// The input is not UTF-8.
    NotUtf8,
    /// The input stops in the middle of a value.
    UnexpectedEnd,
    /// Something else stands where this was needed.
    Expected(&'static str),
    /// A comma right before `]` or `}`.
    TrailingComma,
    /// A comment. JSON has none.
    Comment,
    /// The same key twice in one object.
    DuplicateKey(String),
    /// A number that breaks the grammar, such as `01` or `1.`.
    BadNumber,
    /// A backslash followed by something that is not an escape.
    BadEscape,
    /// A `\u` escape that is only half of a surrogate pair.
    LoneSurrogate,
    /// A raw control character inside a string.
    ControlCharacter,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => f.write_str("the document is too large"),
            Self::TooDeep => f.write_str("the document is nested too deeply"),
            Self::NotUtf8 => f.write_str("the document is not UTF-8"),
            Self::UnexpectedEnd => f.write_str("the document stops too early"),
            Self::Expected(what) => write!(f, "expected {what}"),
            Self::TrailingComma => f.write_str("a comma must be followed by another item"),
            Self::Comment => f.write_str("comments are not allowed"),
            Self::DuplicateKey(key) => write!(f, "the key \"{key}\" appears twice"),
            Self::BadNumber => f.write_str("this is not a valid number"),
            Self::BadEscape => f.write_str("this is not a valid escape"),
            Self::LoneSurrogate => f.write_str("half of a surrogate pair"),
            Self::ControlCharacter => f.write_str("a control character inside a string"),
        }
    }
}

/// Why a document could not be read, and where. Lines and columns start at
/// one; a column counts characters, not bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub kind: ErrorKind,
    pub line: usize,
    pub column: usize,
}

impl ParseError {
    pub(super) fn at(input: &[u8], offset: usize, kind: ErrorKind) -> Self {
        let before = &input[..offset.min(input.len())];
        let line_start = before
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |newline| newline + 1);
        Self {
            kind,
            line: 1 + before.iter().filter(|byte| **byte == b'\n').count(),
            // Continuation bytes belong to the character before them.
            column: 1 + before[line_start..]
                .iter()
                .filter(|byte| **byte & 0xC0 != 0x80)
                .count(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.kind
        )
    }
}

impl std::error::Error for ParseError {}
