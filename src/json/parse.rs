//! The parser: RFC 8259 and nothing more.

use super::error::{ErrorKind, ParseError};
use super::value::{Number, Object, Value};

/// Largest input the parser takes unless told otherwise. Far above any file
/// the app reads; a larger one is a mistake or an attack.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;

/// Deepest nesting of arrays and objects the parser takes. Nesting is parsed
/// by recursion, so this is also what keeps the stack small.
pub const MAX_DEPTH: usize = 128;

/// How much input the parser is willing to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_bytes: usize,
    /// Values above [`MAX_DEPTH`] count as [`MAX_DEPTH`].
    pub max_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: MAX_BYTES,
            max_depth: MAX_DEPTH,
        }
    }
}

/// Reads a document with the default limits.
pub fn parse(text: &str) -> Result<Value, ParseError> {
    parse_with(text, Limits::default())
}

/// Reads a document from the bytes of a file, with the default limits.
pub fn parse_bytes(bytes: &[u8]) -> Result<Value, ParseError> {
    let limits = Limits::default();
    if bytes.len() > limits.max_bytes {
        return Err(ParseError::at(bytes, 0, ErrorKind::TooLarge));
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => parse_with(text, limits),
        Err(error) => Err(ParseError::at(
            bytes,
            error.valid_up_to(),
            ErrorKind::NotUtf8,
        )),
    }
}

/// Reads a document within the given limits.
pub fn parse_with(text: &str, limits: Limits) -> Result<Value, ParseError> {
    if text.len() > limits.max_bytes {
        return Err(ParseError::at(text.as_bytes(), 0, ErrorKind::TooLarge));
    }
    // Windows editors still put a byte order mark in front of UTF-8.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut parser = Parser {
        text,
        pos: 0,
        max_depth: limits.max_depth.min(MAX_DEPTH),
    };
    parser.document()
}

struct Parser<'a> {
    text: &'a str,
    /// Byte offset of the next unread byte. Always on a character boundary
    /// when a string slice is taken, because slices start and end at ASCII.
    pos: usize,
    max_depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.pos).copied()
    }

    fn error_at(&self, offset: usize, kind: ErrorKind) -> ParseError {
        ParseError::at(self.text.as_bytes(), offset, kind)
    }

    fn fail<T>(&self, kind: ErrorKind) -> Result<T, ParseError> {
        Err(self.error_at(self.pos, kind))
    }

    /// Fails because the next byte is not `what`, naming the likelier
    /// mistakes for what they are.
    fn unexpected<T>(&self, what: &'static str) -> Result<T, ParseError> {
        self.fail(match self.peek() {
            None => ErrorKind::UnexpectedEnd,
            Some(b'/') => ErrorKind::Comment,
            Some(_) => ErrorKind::Expected(what),
        })
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn document(&mut self) -> Result<Value, ParseError> {
        self.skip_whitespace();
        let value = self.value(0)?;
        self.skip_whitespace();
        match self.peek() {
            None => Ok(value),
            Some(_) => self.unexpected("the end of the document"),
        }
    }

    /// Reads one value. `depth` counts the arrays and objects around it.
    fn value(&mut self, depth: usize) -> Result<Value, ParseError> {
        match self.peek() {
            Some(b'{') => self.object(depth + 1),
            Some(b'[') => self.array(depth + 1),
            Some(b'"') => self.string().map(Value::String),
            Some(b'-' | b'0'..=b'9') => self.number().map(Value::Number),
            Some(b't') => self.literal("true", Value::Bool(true)),
            Some(b'f') => self.literal("false", Value::Bool(false)),
            Some(b'n') => self.literal("null", Value::Null),
            _ => self.unexpected("a value"),
        }
    }

    fn literal(&mut self, word: &str, value: Value) -> Result<Value, ParseError> {
        if self.text.as_bytes()[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(value)
        } else {
            self.unexpected("a value")
        }
    }

    /// Steps into an array or object: checks the depth, passes the opening
    /// bracket and tells whether the container is empty.
    fn open(&mut self, depth: usize, close: u8) -> Result<bool, ParseError> {
        if depth > self.max_depth {
            return self.fail(ErrorKind::TooDeep);
        }
        self.pos += 1;
        self.skip_whitespace();
        let empty = self.peek() == Some(close);
        if empty {
            self.pos += 1;
        }
        Ok(empty)
    }

    /// Reads what follows an item: a comma, or the closing bracket. Tells
    /// whether the container is closed.
    fn close(&mut self, close: u8, what: &'static str) -> Result<bool, ParseError> {
        self.skip_whitespace();
        match self.peek() {
            Some(byte) if byte == close => {
                self.pos += 1;
                Ok(true)
            }
            Some(b',') => {
                let comma = self.pos;
                self.pos += 1;
                self.skip_whitespace();
                if self.peek() == Some(close) {
                    return Err(self.error_at(comma, ErrorKind::TrailingComma));
                }
                Ok(false)
            }
            _ => self.unexpected(what),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, ParseError> {
        let mut items = Vec::new();
        let mut closed = self.open(depth, b']')?;
        while !closed {
            items.push(self.value(depth)?);
            closed = self.close(b']', "',' or ']'")?;
        }
        Ok(Value::Array(items))
    }

    fn object(&mut self, depth: usize) -> Result<Value, ParseError> {
        let mut entries = Vec::new();
        let mut key_offsets = Vec::new();
        let mut closed = self.open(depth, b'}')?;
        while !closed {
            if self.peek() != Some(b'"') {
                return self.unexpected("a key in double quotes");
            }
            key_offsets.push(self.pos);
            let key = self.string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return self.unexpected("':'");
            }
            self.pos += 1;
            self.skip_whitespace();
            entries.push((key, self.value(depth)?));
            closed = self.close(b'}', "',' or '}'")?;
        }
        self.unique(entries, &key_offsets)
    }

    /// Turns the entries into an object, unless a key appears twice. Sorting
    /// positions keeps this fast for objects with very many keys.
    fn unique(
        &self,
        entries: Vec<(String, Value)>,
        offsets: &[usize],
    ) -> Result<Value, ParseError> {
        let mut order: Vec<usize> = (0..entries.len()).collect();
        order.sort_by(|left, right| entries[*left].0.cmp(&entries[*right].0));
        // The sort is stable, so of two equal keys the later one comes
        // second. The first repeat in the document is the one reported.
        let repeat = order
            .windows(2)
            .filter(|pair| entries[pair[0]].0 == entries[pair[1]].0)
            .map(|pair| pair[1])
            .min();
        match repeat {
            Some(index) => {
                let key = entries[index].0.clone();
                Err(self.error_at(offsets[index], ErrorKind::DuplicateKey(key)))
            }
            None => Ok(Value::Object(Object::from_unique(entries))),
        }
    }

    fn string(&mut self) -> Result<String, ParseError> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            let start = self.pos;
            while matches!(self.peek(), Some(byte) if byte != b'"' && byte != b'\\' && byte >= 0x20)
            {
                self.pos += 1;
            }
            out.push_str(&self.text[start..self.pos]);
            match self.peek() {
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => out.push(self.escape()?),
                Some(_) => return self.fail(ErrorKind::ControlCharacter),
                None => return self.fail(ErrorKind::UnexpectedEnd),
            }
        }
    }

    fn escape(&mut self) -> Result<char, ParseError> {
        let start = self.pos;
        self.pos += 1;
        let character = match self.peek() {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                self.pos += 1;
                return self.unicode_escape(start);
            }
            Some(_) => return Err(self.error_at(start, ErrorKind::BadEscape)),
            None => return self.fail(ErrorKind::UnexpectedEnd),
        };
        self.pos += 1;
        Ok(character)
    }

    /// Reads the digits of a `\u` escape that began at `start`, and the
    /// second half when the first is the high half of a surrogate pair.
    fn unicode_escape(&mut self, start: usize) -> Result<char, ParseError> {
        let lone = |parser: &Self| parser.error_at(start, ErrorKind::LoneSurrogate);
        let first = self.hex4(start)?;
        let code = match first {
            0xD800..=0xDBFF => {
                if !self.text.as_bytes()[self.pos..].starts_with(b"\\u") {
                    return Err(lone(self));
                }
                self.pos += 2;
                let second = self.hex4(start)?;
                if !(0xDC00..=0xDFFF).contains(&second) {
                    return Err(lone(self));
                }
                0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
            }
            _ => first,
        };
        // Fails only for a low half that came without its high half.
        char::from_u32(code).ok_or_else(|| lone(self))
    }

    fn hex4(&mut self, start: usize) -> Result<u32, ParseError> {
        let mut code = 0;
        for _ in 0..4 {
            let Some(byte) = self.peek() else {
                return self.fail(ErrorKind::UnexpectedEnd);
            };
            let Some(digit) = char::from(byte).to_digit(16) else {
                return Err(self.error_at(start, ErrorKind::BadEscape));
            };
            code = code * 16 + digit;
            self.pos += 1;
        }
        Ok(code)
    }

    fn number(&mut self) -> Result<Number, ParseError> {
        let start = self.pos;
        let bad = |parser: &Self| parser.error_at(start, ErrorKind::BadNumber);
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        // A leading zero stands alone: `0`, `0.5`, but never `05`.
        let whole = match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                !matches!(self.peek(), Some(b'0'..=b'9'))
            }
            _ => self.digits(),
        };
        if !whole {
            return Err(bad(self));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !self.digits() {
                return Err(bad(self));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !self.digits() {
                return Err(bad(self));
            }
        }
        Ok(Number::from_checked(&self.text[start..self.pos]))
    }

    /// Passes a run of digits and tells whether there was at least one.
    fn digits(&mut self) -> bool {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        self.pos > start
    }
}

#[cfg(test)]
mod reject_tests;
#[cfg(test)]
mod tests;
