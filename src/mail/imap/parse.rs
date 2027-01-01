//! Reads what an IMAP server sends: first where an answer ends, then the
//! words in it. Everything is bounded, and nothing in it is trusted.

use crate::theme::mail::{MAX_REPLY_BYTES, MAX_REPLY_DEPTH};

/// The server sent something that is no answer, or one that is too large.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Odd;

/// A word of an answer.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Token {
    Nil,
    Atom(Vec<u8>),
    /// A string in quotes, or one that came with its length.
    Text(Vec<u8>),
    List(Vec<Token>),
}

impl Token {
    /// Whether it is this atom, in capitals or not.
    pub(super) fn is(&self, word: &str) -> bool {
        matches!(self, Self::Atom(atom) if atom.eq_ignore_ascii_case(word.as_bytes()))
    }

    pub(super) fn number(&self) -> Option<u32> {
        match self {
            Self::Atom(atom) => std::str::from_utf8(atom).ok()?.parse().ok(),
            _ => None,
        }
    }

    pub(super) fn bytes(&self) -> &[u8] {
        match self {
            Self::Atom(bytes) | Self::Text(bytes) => bytes,
            _ => &[],
        }
    }

    pub(super) fn list(&self) -> &[Token] {
        match self {
            Self::List(tokens) => tokens,
            _ => &[],
        }
    }
}

/// How an answer that ends a command, or stands by itself, turned out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Status {
    Ok,
    No,
    Bad,
    Bye,
    PreAuth,
}

impl Status {
    fn of(word: &str) -> Option<Self> {
        let known = [
            ("OK", Self::Ok),
            ("NO", Self::No),
            ("BAD", Self::Bad),
            ("BYE", Self::Bye),
            ("PREAUTH", Self::PreAuth),
        ];
        let mut known = known.into_iter();
        let found = known.find(|(name, _)| name.eq_ignore_ascii_case(word));
        found.map(|(_, status)| status)
    }
}

/// One answer of the server.
pub(super) enum Reply {
    /// It waits for the rest of a command.
    GoOn,
    /// The command with this tag is done.
    Done {
        tag: String,
        status: Status,
        text: String,
    },
    /// It says something about itself.
    Says(Status),
    /// What it can do, in capitals.
    Capability(String),
    Data(Vec<Token>),
}

/// How many bytes of `buffer` the first answer takes, once all of it is
/// there.
pub(super) fn first_reply(buffer: &[u8]) -> Result<Option<usize>, Odd> {
    let mut at = 0;
    loop {
        let rest = buffer.get(at..).unwrap_or_default();
        let Some(end) = rest.windows(2).position(|pair| pair == b"\r\n") else {
            return if buffer.len() > MAX_REPLY_BYTES {
                Err(Odd)
            } else {
                Ok(None)
            };
        };
        let line = &rest[..end];
        at += end + 2;
        match literal_length(line) {
            None => return Ok(Some(at)),
            Some(length) => at = at.checked_add(length).ok_or(Odd)?,
        }
        if at > MAX_REPLY_BYTES {
            return Err(Odd);
        }
        if at > buffer.len() {
            return Ok(None);
        }
    }
}

/// The length at the end of a line that says how many bytes follow.
fn literal_length(line: &[u8]) -> Option<usize> {
    let inner = line.strip_suffix(b"}")?;
    let open = inner.iter().rposition(|byte| *byte == b'{')?;
    let digits = std::str::from_utf8(&inner[open + 1..]).ok()?;
    let plain = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    plain.then(|| digits.parse().unwrap_or(usize::MAX))
}

/// Reads one whole answer, as [`first_reply`] measured it.
pub(super) fn reply(answer: &[u8]) -> Result<Reply, Odd> {
    let answer = answer.strip_suffix(b"\r\n").unwrap_or(answer);
    if answer.first() == Some(&b'+') {
        return Ok(Reply::GoOn);
    }
    let (tag, rest) = word(answer);
    let (first, after) = word(rest);
    let status = Status::of(&first);
    if tag != "*" {
        return Ok(Reply::Done {
            tag,
            status: status.ok_or(Odd)?,
            text: String::from_utf8_lossy(after).into_owned(),
        });
    }
    if let Some(status) = status {
        return Ok(Reply::Says(status));
    }
    if first.eq_ignore_ascii_case("CAPABILITY") {
        let text = String::from_utf8_lossy(after).to_ascii_uppercase();
        return Ok(Reply::Capability(text));
    }
    let mut reader = Reader { rest };
    reader.tokens(0).map(Reply::Data)
}

/// The first word of a line, and what follows it.
fn word(line: &[u8]) -> (String, &[u8]) {
    let end = line.iter().position(|byte| *byte == b' ');
    let (word, rest) = line.split_at(end.unwrap_or(line.len()));
    let rest = rest.strip_prefix(b" ").unwrap_or(rest);
    (String::from_utf8_lossy(word).into_owned(), rest)
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl Reader<'_> {
    fn take(&mut self) -> Option<u8> {
        let (first, rest) = self.rest.split_first()?;
        self.rest = rest;
        Some(*first)
    }

    /// The words up to the end of the list, or of the answer.
    fn tokens(&mut self, depth: usize) -> Result<Vec<Token>, Odd> {
        if depth > MAX_REPLY_DEPTH {
            return Err(Odd);
        }
        let mut tokens = Vec::new();
        loop {
            match self.rest.first() {
                None if depth == 0 => return Ok(tokens),
                None => return Err(Odd),
                Some(b' ') => {
                    self.take();
                }
                Some(b')') if depth > 0 => {
                    self.take();
                    return Ok(tokens);
                }
                Some(b'(') => {
                    self.take();
                    tokens.push(Token::List(self.tokens(depth + 1)?));
                }
                Some(b'"') => {
                    self.take();
                    tokens.push(Token::Text(self.quoted()?));
                }
                Some(b'{') => tokens.push(Token::Text(self.literal()?)),
                Some(_) => tokens.push(self.atom()),
            }
        }
    }

    fn quoted(&mut self) -> Result<Vec<u8>, Odd> {
        let mut text = Vec::new();
        loop {
            match self.take().ok_or(Odd)? {
                b'"' => return Ok(text),
                b'\\' => text.push(self.take().ok_or(Odd)?),
                byte => text.push(byte),
            }
        }
    }

    fn literal(&mut self) -> Result<Vec<u8>, Odd> {
        let end = self.rest.windows(2).position(|pair| pair == b"\r\n");
        let end = end.ok_or(Odd)?;
        let length = literal_length(&self.rest[..end]).ok_or(Odd)?;
        let from = end + 2;
        let to = from.checked_add(length).ok_or(Odd)?;
        let text = self.rest.get(from..to).ok_or(Odd)?.to_vec();
        self.rest = &self.rest[to..];
        Ok(text)
    }

    /// Anything up to a space or a bracket of a list. `BODY[]<0>` and
    /// `\Seen` are such words too.
    fn atom(&mut self) -> Token {
        let ends = |byte: &u8| matches!(byte, b' ' | b'(' | b')');
        let from = 1.min(self.rest.len());
        let end = self.rest[from..].iter().position(ends);
        let (atom, rest) = self
            .rest
            .split_at(end.map_or(self.rest.len(), |end| end + from));
        self.rest = rest;
        if atom.eq_ignore_ascii_case(b"NIL") {
            Token::Nil
        } else {
            Token::Atom(atom.to_vec())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(answer: &[u8]) -> Vec<Token> {
        match reply(answer) {
            Ok(Reply::Data(tokens)) => tokens,
            _ => panic!("no data"),
        }
    }

    #[test]
    fn an_answer_ends_at_its_line_and_after_what_it_announces() {
        assert_eq!(first_reply(b"* OK hello"), Ok(None));
        assert_eq!(first_reply(b"* OK hello\r"), Ok(None));
        assert_eq!(first_reply(b"* OK hello\r\n* 1"), Ok(Some(12)));
        let whole = b"* 1 FETCH (BODY[] {4}\r\na\r\nb)\r\n";
        for cut in 0..whole.len() {
            assert_eq!(first_reply(&whole[..cut]), Ok(None), "{cut}");
        }
        assert_eq!(first_reply(whole), Ok(Some(whole.len())));
    }

    #[test]
    fn an_answer_that_is_too_large_is_refused_before_it_comes() {
        assert_eq!(first_reply(b"* 1 FETCH (BODY[] {99999999}\r\n"), Err(Odd));
        let huge = format!("* 1 {{{}}}\r\n", "9".repeat(40));
        assert_eq!(first_reply(huge.as_bytes()), Err(Odd));
        assert_eq!(first_reply(&vec![b'a'; MAX_REPLY_BYTES + 1]), Err(Odd));
    }

    #[test]
    fn the_words_of_an_answer_come_out_as_they_were_meant() {
        let tokens =
            data(b"* 7 FETCH (UID 12 FLAGS (\\Seen) S NIL \"a \\\"b\\\"\" {3}\r\n(c))\r\n");
        assert_eq!(tokens[0].number(), Some(7));
        assert!(tokens[1].is("fetch"));
        let inner = tokens[2].list();
        assert!(inner[0].is("UID") && inner[3].list()[0].is("\\seen"));
        assert!(matches!(inner[5], Token::Nil));
        assert_eq!(inner[6].bytes(), b"a \"b\"");
        assert_eq!(inner[7].bytes(), b"(c)");
    }

    #[test]
    fn brackets_in_what_a_server_says_are_only_words() {
        let Ok(Reply::Done { tag, status, text }) = reply(b"A1 NO [X] it's (half\r\n") else {
            panic!("not done");
        };
        assert_eq!((tag.as_str(), status), ("A1", Status::No));
        assert_eq!(text, "[X] it's (half");
        assert!(matches!(
            reply(b"* bye (\r\n"),
            Ok(Reply::Says(Status::Bye))
        ));
        assert!(matches!(reply(b"+ idling\r\n"), Ok(Reply::GoOn)));
    }

    #[test]
    fn a_broken_answer_is_no_answer() {
        let deep = format!("* 1 {}\r\n", "(".repeat(MAX_REPLY_DEPTH + 5));
        let broken = [
            "* 1 FETCH (UID 2\r\n",
            "* 1 FETCH \"open\r\n",
            "* 1 {9}\r\n",
            "A1 HELLO\r\n",
            "\r\n",
            deep.as_str(),
        ];
        for answer in broken {
            assert!(reply(answer.as_bytes()).is_err(), "{answer}");
        }
    }
}
