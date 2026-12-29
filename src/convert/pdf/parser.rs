//! Objects, read from the words of a PDF.

use std::ops::Range;

use super::lexer::{Lexer, Token};
use super::object::{Bad, Dict, Object};
use crate::theme::convert::PDF_MAX_DEPTH;

/// The object that starts at the lexer's place.
pub fn object(lexer: &mut Lexer) -> Result<Object, Bad> {
    let token = lexer.token()?;
    from_token(lexer, token, 0)
}

fn from_token(lexer: &mut Lexer, token: Token, depth: usize) -> Result<Object, Bad> {
    if depth > PDF_MAX_DEPTH {
        return Err(Bad::Damaged);
    }
    Ok(match token {
        Token::Integer(value) => reference(lexer, value).unwrap_or(Object::Integer(value)),
        Token::Real(text) => Object::Real(text.to_owned()),
        Token::Name(name) => Object::Name(name),
        Token::String(text) => Object::String(text),
        Token::ArrayOpen => {
            let mut items = Vec::new();
            loop {
                match lexer.token()? {
                    Token::ArrayClose => break Object::Array(items),
                    token => items.push(from_token(lexer, token, depth + 1)?),
                }
            }
        }
        Token::DictOpen => Object::Dict(dict(lexer, depth)?),
        Token::Word(b"true") => Object::Bool(true),
        Token::Word(b"false") => Object::Bool(false),
        Token::Word(b"null") => Object::Null,
        Token::ArrayClose | Token::DictClose | Token::Word(_) => return Err(Bad::Damaged),
    })
}

/// The rest of a table whose opening bracket was read.
fn dict(lexer: &mut Lexer, depth: usize) -> Result<Dict, Bad> {
    let mut dict = Dict::default();
    loop {
        match lexer.token()? {
            Token::DictClose => return Ok(dict),
            Token::Name(key) => {
                let token = lexer.token()?;
                let value = from_token(lexer, token, depth + 1)?;
                // The first of two values under one name counts.
                if !dict.entries().any(|(name, _)| name == key) {
                    dict.set(&key, value);
                }
            }
            _ => return Err(Bad::Damaged),
        }
    }
}

/// A whole number is a pointer when a second number and `R` follow it.
fn reference(lexer: &mut Lexer, number: i64) -> Option<Object> {
    let back = lexer.at;
    let follows = matches!(lexer.token(), Ok(Token::Integer(0..=65_535)))
        && matches!(lexer.token(), Ok(Token::Word(b"R")));
    let pointer = u32::try_from(number).ok().filter(|_| follows);
    if pointer.is_none() {
        lexer.at = back;
    }
    pointer.map(Object::Reference)
}

/// The numbered object that starts at `offset`: `12 0 obj ... endobj`.
///
/// `length_of` gives the value of a stream's length when that is kept in
/// another object.
pub fn numbered(
    data: &[u8],
    offset: usize,
    length_of: &dyn Fn(u32) -> Option<usize>,
) -> Result<(u32, Object), Bad> {
    let mut lexer = Lexer::new(data, offset);
    let Token::Integer(number) = lexer.token()? else {
        return Err(Bad::Damaged);
    };
    let number = u32::try_from(number).map_err(|_| Bad::Damaged)?;
    let generation = lexer.token()?;
    let keyword = lexer.token()?;
    if !matches!(generation, Token::Integer(_)) || keyword != Token::Word(b"obj") {
        return Err(Bad::Damaged);
    }
    let object = object(&mut lexer)?;
    let Object::Dict(dict) = object else {
        return Ok((number, object));
    };
    // A table may be followed by bytes. Anything else ends the object.
    if lexer.token() != Ok(Token::Word(b"stream")) {
        return Ok((number, Object::Dict(dict)));
    }
    let length = match dict.get("Length") {
        Some(Object::Reference(number)) => length_of(*number),
        Some(length) => length.as_index(),
        None => None,
    };
    let bytes = stream_bytes(data, lexer.at, length)?;
    Ok((number, Object::Stream(dict, bytes)))
}

/// Where the bytes of a stream are, from just after the word `stream`.
fn stream_bytes(data: &[u8], after: usize, length: Option<usize>) -> Result<Range<usize>, Bad> {
    // The word is followed by one line end, which is not part of the bytes.
    let start = match data.get(after..).ok_or(Bad::Damaged)? {
        [b'\r', b'\n', ..] => after + 2,
        [b'\r' | b'\n', ..] => after + 1,
        _ => after,
    };
    let stated = length.and_then(|length| start.checked_add(length));
    if let Some(end) = stated.filter(|&end| end <= data.len()) {
        let mut lexer = Lexer::new(data, end);
        if lexer.token() == Ok(Token::Word(b"endstream")) {
            return Ok(start..end);
        }
    }
    // A wrong length is a common fault. The closing word then says where
    // the bytes end, less the line end that comes before it.
    const CLOSE: &[u8] = b"endstream";
    let rest = &data[start..];
    let found = rest.windows(CLOSE.len()).position(|window| window == CLOSE);
    let mut end = start + found.ok_or(Bad::Damaged)?;
    if end > start && data[end - 1] == b'\n' {
        end -= 1;
    }
    if end > start && data[end - 1] == b'\r' {
        end -= 1;
    }
    Ok(start..end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &[u8]) -> Result<Object, Bad> {
        object(&mut Lexer::new(text, 0))
    }

    fn no_length(_: u32) -> Option<usize> {
        None
    }

    #[test]
    fn a_table_holds_every_kind_of_object() {
        let text = b"<< /A 1 /B [2 0 R 3 4.5 (x)] /C << /D true /E null >> /F /G >>";
        let Object::Dict(dict) = parse(text).unwrap() else {
            panic!("not a table");
        };
        assert_eq!(dict.get("A"), Some(&Object::Integer(1)));
        let items = vec![
            Object::Reference(2),
            Object::Integer(3),
            Object::Real("4.5".to_owned()),
            Object::String(b"x".to_vec()),
        ];
        assert_eq!(dict.get("B"), Some(&Object::Array(items)));
        let inner = dict.get("C").and_then(Object::as_dict).unwrap();
        assert_eq!(inner.get("D"), Some(&Object::Bool(true)));
        assert_eq!(inner.get("E"), Some(&Object::Null));
        assert!(dict.get("F").unwrap().is_name("G"));
        assert!(!dict.has("D"));
    }

    #[test]
    fn numbers_are_only_a_pointer_with_the_letter_behind_them() {
        let items = |text: &[u8]| match parse(text) {
            Ok(Object::Array(items)) => items,
            other => panic!("{other:?}"),
        };
        assert_eq!(items(b"[1 0 R]"), [Object::Reference(1)]);
        let plain = [Object::Integer(1), Object::Integer(0), Object::Integer(2)];
        assert_eq!(items(b"[1 0 2]"), plain);
        let mixed = [Object::Integer(7), Object::Reference(8)];
        assert_eq!(items(b"[7 8 0 R]"), mixed);
    }

    #[test]
    fn what_is_not_an_object_is_damage() {
        for text in [
            &b"<< /A >>"[..],
            b"[1 2",
            b"<< 1 2 >>",
            b"]",
            b"obj",
            b"<< /A 1",
        ] {
            assert_eq!(parse(text), Err(Bad::Damaged), "{text:?}");
        }
        let deep = [&b"["[..]].repeat(PDF_MAX_DEPTH + 2).concat();
        assert_eq!(parse(&deep), Err(Bad::Damaged));
    }

    #[test]
    fn a_numbered_object_is_read_with_its_number() {
        let data = b"junk 12 0 obj\n<< /K (v) >>\nendobj\n";
        let (number, object) = numbered(data, 5, &no_length).unwrap();
        assert_eq!(number, 12);
        assert_eq!(
            object.as_dict().unwrap().get("K"),
            Some(&Object::String(b"v".to_vec()))
        );
        let (number, object) = numbered(b"3 0 obj 42 endobj", 0, &no_length).unwrap();
        assert_eq!((number, object), (3, Object::Integer(42)));
        assert_eq!(numbered(b"3 0 R", 0, &no_length), Err(Bad::Damaged));
        assert_eq!(
            numbered(b"x 0 obj 1 endobj", 0, &no_length),
            Err(Bad::Damaged)
        );
    }

    #[test]
    fn a_stream_is_found_by_its_length_or_by_its_closing_word() {
        let bytes_of = |data: &[u8], length_of: &dyn Fn(u32) -> Option<usize>| {
            let (_, object) = numbered(data, 0, length_of).unwrap();
            let Object::Stream(_, range) = object else {
                panic!("not a stream");
            };
            data[range].to_vec()
        };
        let stated = b"1 0 obj << /Length 5 >> stream\r\nab\ncd\nendstream endobj";
        assert_eq!(bytes_of(stated, &no_length), b"ab\ncd");
        let elsewhere = b"1 0 obj << /Length 9 0 R >> stream\nabcde\nendstream endobj";
        let five = |number: u32| (number == 9).then_some(5);
        assert_eq!(bytes_of(elsewhere, &five), b"abcde");
        // A wrong or missing length: the closing word decides.
        let wrong = b"1 0 obj << /Length 2 >> stream\nabcde\r\nendstream endobj";
        assert_eq!(bytes_of(wrong, &no_length), b"abcde");
        assert_eq!(bytes_of(elsewhere, &no_length), b"abcde");
        let far = b"1 0 obj << /Length 999 >> stream\nabcde\nendstream endobj";
        assert_eq!(bytes_of(far, &no_length), b"abcde");

        let open = b"1 0 obj << /Length 5 >> stream\nabcde";
        assert_eq!(numbered(open, 0, &no_length), Err(Bad::Damaged));
    }
}
