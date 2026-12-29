//! The words of a PDF: numbers, names, strings, brackets and keywords.

use std::str;

use super::object::Bad;

#[derive(Clone, Debug, PartialEq)]
pub enum Token<'a> {
    Integer(i64),
    Real(&'a str),
    Name(Vec<u8>),
    String(Vec<u8>),
    ArrayOpen,
    ArrayClose,
    DictOpen,
    DictClose,
    /// A bare word such as `obj`, `R` or `true`.
    Word(&'a [u8]),
}

pub const fn is_space(byte: u8) -> bool {
    matches!(byte, 0 | b'\t' | b'\n' | 0x0C | b'\r' | b' ')
}

const fn is_delimiter(byte: u8) -> bool {
    matches!(
        byte,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

const fn is_regular(byte: u8) -> bool {
    !is_space(byte) && !is_delimiter(byte)
}

fn hex_digit(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|digit| digit as u8)
}

/// Reads words from a place in the file onwards.
pub struct Lexer<'a> {
    pub data: &'a [u8],
    pub at: usize,
}

impl<'a> Lexer<'a> {
    pub const fn new(data: &'a [u8], at: usize) -> Self {
        Self { data, at }
    }

    fn peek(&self) -> Option<u8> {
        self.data.get(self.at).copied()
    }

    /// Moves past blanks and comments.
    pub fn skip_space(&mut self) {
        while let Some(byte) = self.peek() {
            if byte == b'%' {
                while self
                    .peek()
                    .is_some_and(|byte| byte != b'\n' && byte != b'\r')
                {
                    self.at += 1;
                }
            } else if is_space(byte) {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    /// The next word. The end of the data is damage too: nothing in a
    /// sound file ends in the middle of something.
    pub fn token(&mut self) -> Result<Token<'a>, Bad> {
        self.skip_space();
        let byte = self.peek().ok_or(Bad::Damaged)?;
        let next = self.data.get(self.at + 1).copied();
        self.at += 1;
        match (byte, next) {
            (b'[', _) => Ok(Token::ArrayOpen),
            (b']', _) => Ok(Token::ArrayClose),
            (b'<', Some(b'<')) | (b'>', Some(b'>')) => {
                self.at += 1;
                let open = byte == b'<';
                Ok(if open {
                    Token::DictOpen
                } else {
                    Token::DictClose
                })
            }
            (b'<', _) => self.hex_string(),
            (b'(', _) => self.literal_string(),
            (b'/', _) => self.name(),
            _ if is_regular(byte) => {
                self.at -= 1;
                Ok(self.regular())
            }
            _ => Err(Bad::Damaged),
        }
    }

    /// A number or a bare word.
    fn regular(&mut self) -> Token<'a> {
        let start = self.at;
        while self.peek().is_some_and(is_regular) {
            self.at += 1;
        }
        let word = &self.data[start..self.at];
        let sign = usize::from(matches!(word[0], b'+' | b'-'));
        let digits = &word[sign..];
        let dots = digits.iter().filter(|&&byte| byte == b'.').count();
        let numeric = digits
            .iter()
            .all(|byte| byte.is_ascii_digit() || *byte == b'.');
        let has_digit = digits.iter().any(u8::is_ascii_digit);
        let text = str::from_utf8(word).ok().filter(|_| numeric && has_digit);
        match (text, dots) {
            (Some(text), 0) => match text.parse() {
                Ok(value) => Token::Integer(value),
                // Too long for a whole number: still a number.
                Err(_) => Token::Real(text),
            },
            (Some(text), 1) => Token::Real(text),
            _ => Token::Word(word),
        }
    }

    fn name(&mut self) -> Result<Token<'a>, Bad> {
        let mut name = Vec::new();
        while let Some(byte) = self.peek().filter(|&byte| is_regular(byte)) {
            self.at += 1;
            let escaped = (byte == b'#')
                .then(|| self.data.get(self.at..self.at + 2))
                .flatten()
                .and_then(|pair| Some(hex_digit(pair[0])? << 4 | hex_digit(pair[1])?));
            match escaped {
                Some(value) => {
                    name.push(value);
                    self.at += 2;
                }
                None => name.push(byte),
            }
        }
        Ok(Token::Name(name))
    }

    fn hex_string(&mut self) -> Result<Token<'a>, Bad> {
        let mut digits = Vec::new();
        loop {
            let byte = self.peek().ok_or(Bad::Damaged)?;
            self.at += 1;
            match hex_digit(byte) {
                Some(digit) => digits.push(digit),
                None if byte == b'>' => break,
                None if is_space(byte) => {}
                None => return Err(Bad::Damaged),
            }
        }
        // A missing last digit counts as zero.
        if digits.len() % 2 == 1 {
            digits.push(0);
        }
        let bytes = digits.chunks(2).map(|pair| pair[0] << 4 | pair[1]);
        Ok(Token::String(bytes.collect()))
    }

    fn literal_string(&mut self) -> Result<Token<'a>, Bad> {
        let mut text = Vec::new();
        let mut depth = 1;
        loop {
            let byte = self.peek().ok_or(Bad::Damaged)?;
            self.at += 1;
            match byte {
                b'\\' => self.escape(&mut text)?,
                b'(' => {
                    depth += 1;
                    text.push(byte);
                }
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(Token::String(text));
                    }
                    text.push(byte);
                }
                // Any line end inside a string is a plain line feed.
                b'\r' => {
                    if self.peek() == Some(b'\n') {
                        self.at += 1;
                    }
                    text.push(b'\n');
                }
                _ => text.push(byte),
            }
        }
    }

    /// What follows a backslash in a string.
    fn escape(&mut self, text: &mut Vec<u8>) -> Result<(), Bad> {
        let byte = self.peek().ok_or(Bad::Damaged)?;
        self.at += 1;
        match byte {
            b'n' => text.push(b'\n'),
            b'r' => text.push(b'\r'),
            b't' => text.push(b'\t'),
            b'b' => text.push(8),
            b'f' => text.push(12),
            b'0'..=b'7' => {
                let mut value = u32::from(byte - b'0');
                for _ in 0..2 {
                    match self.peek() {
                        Some(digit @ b'0'..=b'7') => {
                            value = value * 8 + u32::from(digit - b'0');
                            self.at += 1;
                        }
                        _ => break,
                    }
                }
                text.push(value as u8);
            }
            // A backslash at the end of a line joins it to the next.
            b'\r' => {
                if self.peek() == Some(b'\n') {
                    self.at += 1;
                }
            }
            b'\n' => {}
            other => text.push(other),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &[u8]) -> Vec<Token<'_>> {
        let mut lexer = Lexer::new(text, 0);
        let mut tokens = Vec::new();
        while let Ok(token) = lexer.token() {
            tokens.push(token);
        }
        tokens
    }

    #[test]
    fn numbers_and_words_are_told_apart() {
        let found = tokens(b"12 -7 +3 4.5 -.25 6. obj R true 1.2.3 - 99999999999999999999");
        let expected = [
            Token::Integer(12),
            Token::Integer(-7),
            Token::Integer(3),
            Token::Real("4.5"),
            Token::Real("-.25"),
            Token::Real("6."),
            Token::Word(b"obj"),
            Token::Word(b"R"),
            Token::Word(b"true"),
            Token::Word(b"1.2.3"),
            Token::Word(b"-"),
            Token::Real("99999999999999999999"),
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn brackets_need_no_blanks_around_them() {
        let found = tokens(b"<</Kids[1 0 R]/N 2>>");
        assert_eq!(found.len(), 10);
        assert_eq!(found[0], Token::DictOpen);
        assert_eq!(found[1], Token::Name(b"Kids".to_vec()));
        assert_eq!(found[2], Token::ArrayOpen);
        assert_eq!(found[6], Token::ArrayClose);
        assert_eq!(found[9], Token::DictClose);
    }

    #[test]
    fn names_decode_their_escapes() {
        let found = tokens(b"/A#20B /Plain /#zz /");
        let names: Vec<&[u8]> = vec![b"A B", b"Plain", b"#zz", b""];
        let expected: Vec<Token> = names
            .iter()
            .map(|name| Token::Name(name.to_vec()))
            .collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn strings_decode_their_escapes() {
        let found =
            tokens(b"(a (nested) b) (line\\nfeed \\101\\7z \\(x\\\\) (one\\\r\ntwo\rthree)");
        let texts: Vec<&[u8]> = vec![b"a (nested) b", b"line\nfeed A\x07z (x\\", b"onetwo\nthree"];
        let expected: Vec<Token> = texts
            .iter()
            .map(|text| Token::String(text.to_vec()))
            .collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn hex_strings_decode() {
        let found = tokens(b"<48 65 6C6c6F> <414> <>");
        let texts: Vec<&[u8]> = vec![b"Hello", b"A@", b""];
        let expected: Vec<Token> = texts
            .iter()
            .map(|text| Token::String(text.to_vec()))
            .collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn comments_are_blanks() {
        let found = tokens(b"1 % a comment ( with brackets\n2%another\r3");
        assert_eq!(
            found,
            [Token::Integer(1), Token::Integer(2), Token::Integer(3)]
        );
    }

    #[test]
    fn what_never_ends_is_damage() {
        for text in [&b"(open"[..], b"<41", b"<4x>", b")", b"", b"   ", b"(a\\"] {
            assert_eq!(Lexer::new(text, 0).token(), Err(Bad::Damaged), "{text:?}");
        }
    }
}
