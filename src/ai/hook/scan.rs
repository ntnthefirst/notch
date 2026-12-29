//! Reading a few text fields out of a hook payload.
//!
//! A hook has milliseconds and reads a bounded part of its input, so the
//! JSON it gets may stop anywhere. This reader takes the text fields at
//! the top of the object as far as the input goes and never fails: what it
//! cannot read, it leaves out. A text that is cut off counts as far as it
//! came, which is fine for a message that is shortened for display anyway.

use std::iter::Peekable;
use std::str::Chars;

/// The wanted fields that were found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Fields(Vec<Field>);

#[derive(Debug, PartialEq, Eq)]
struct Field {
    name: &'static str,
    text: String,
    /// False when the text was cut off, by the limit or by the input.
    complete: bool,
}

impl Fields {
    /// The text of a field, as far as it was read. For text that is only
    /// shown.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.find(key).map(|field| field.text.as_str())
    }

    /// The text of a field, only when all of it was read. For text that
    /// means something, such as an id.
    pub fn whole(&self, key: &str) -> Option<&str> {
        self.find(key)
            .filter(|field| field.complete)
            .map(|field| field.text.as_str())
    }

    fn find(&self, key: &str) -> Option<&Field> {
        self.0.iter().find(|field| field.name == key)
    }
}

/// Reads the top-level text fields named in `wanted`. Each text is kept up
/// to `max_chars` characters. Of a key that comes twice, the first counts.
pub fn strings(payload: &str, wanted: &[&'static str], max_chars: usize) -> Fields {
    let mut fields = Fields::default();
    let mut input = payload.trim_start_matches('\u{feff}').chars().peekable();
    skip_space(&mut input);
    if input.next() != Some('{') {
        return fields;
    }
    loop {
        skip_space(&mut input);
        match input.next() {
            Some(',') => continue,
            Some('"') => {}
            _ => return fields,
        }
        let Some(key) = string(&mut input, max_chars).filter(|key| key.closed) else {
            return fields;
        };
        skip_space(&mut input);
        if input.next() != Some(':') {
            return fields;
        }
        skip_space(&mut input);
        if input.peek() == Some(&'"') {
            input.next();
            let Some(value) = string(&mut input, max_chars) else {
                return fields;
            };
            // A key too long to keep whole is not one that is wanted.
            let name = wanted.iter().find(|name| key.whole && **name == key.text);
            if let Some(name) = name
                && fields.find(name).is_none()
            {
                fields.0.push(Field {
                    name,
                    text: value.text,
                    complete: value.whole && value.closed,
                });
            }
            if !value.closed {
                return fields;
            }
        } else if !skip_value(&mut input) {
            return fields;
        }
    }
}

struct Text {
    text: String,
    /// False when the text was longer than what is kept.
    whole: bool,
    /// False when the input stopped before the closing quote.
    closed: bool,
}

/// Reads a string after its opening quote. Nothing when an escape in it
/// makes no sense.
fn string(input: &mut Peekable<Chars<'_>>, max_chars: usize) -> Option<Text> {
    let mut read = Text {
        text: String::new(),
        whole: true,
        closed: false,
    };
    let mut kept = 0;
    loop {
        let character = match input.next() {
            None => return Some(read),
            Some('"') => {
                read.closed = true;
                return Some(read);
            }
            Some('\\') => match escape(input) {
                Escape::Char(character) => character,
                Escape::CutOff => return Some(read),
                Escape::Bad => return None,
            },
            Some(character) => character,
        };
        if kept < max_chars {
            read.text.push(character);
            kept += 1;
        } else {
            read.whole = false;
        }
    }
}

enum Escape {
    Char(char),
    /// The input stopped in the middle of the escape.
    CutOff,
    Bad,
}

fn escape(input: &mut Peekable<Chars<'_>>) -> Escape {
    let Some(kind) = input.next() else {
        return Escape::CutOff;
    };
    Escape::Char(match kind {
        '"' | '\\' | '/' => kind,
        'b' => '\u{8}',
        'f' => '\u{c}',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'u' => {
            let first = match hex4(input) {
                Ok(unit) => unit,
                Err(escape) => return escape,
            };
            return unicode(first, input);
        }
        _ => return Escape::Bad,
    })
}

/// Finishes a `\u` escape, which may be the first half of a pair.
fn unicode(first: u32, input: &mut Peekable<Chars<'_>>) -> Escape {
    const REPLACEMENT: char = '\u{fffd}';
    if !(0xd800..0xdc00).contains(&first) {
        // A second half on its own names nothing.
        return Escape::Char(char::from_u32(first).unwrap_or(REPLACEMENT));
    }
    let mut ahead = input.clone();
    if ahead.next() != Some('\\') || ahead.next() != Some('u') {
        return Escape::Char(REPLACEMENT);
    }
    match hex4(&mut ahead) {
        Ok(second) if (0xdc00..0xe000).contains(&second) => {
            *input = ahead;
            let scalar = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
            Escape::Char(char::from_u32(scalar).unwrap_or(REPLACEMENT))
        }
        _ => Escape::Char(REPLACEMENT),
    }
}

fn hex4(input: &mut Peekable<Chars<'_>>) -> Result<u32, Escape> {
    let mut unit = 0;
    for _ in 0..4 {
        let digit = input.next().ok_or(Escape::CutOff)?;
        unit = unit * 16 + digit.to_digit(16).ok_or(Escape::Bad)?;
    }
    Ok(unit)
}

fn skip_space(input: &mut Peekable<Chars<'_>>) {
    while input
        .next_if(|character| character.is_ascii_whitespace())
        .is_some()
    {}
}

/// Skips a value that is not a string, up to but not past the comma or
/// brace that ends it. False when the input stops first.
fn skip_value(input: &mut Peekable<Chars<'_>>) -> bool {
    let mut depth = 0_usize;
    loop {
        match input.peek() {
            None => return false,
            Some(',' | '}') if depth == 0 => return true,
            Some('{' | '[') => depth += 1,
            Some('}' | ']') => depth = depth.saturating_sub(1),
            Some('"') => {
                input.next();
                // Nothing is kept of a text inside a skipped value.
                match string(input, 0) {
                    Some(text) if text.closed => continue,
                    _ => return false,
                }
            }
            Some(_) => {}
        }
        input.next();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WANTED: &[&str] = &["session_id", "cwd", "message", "type"];

    fn read(payload: &str) -> Fields {
        strings(payload, WANTED, 20)
    }

    #[test]
    fn wanted_text_fields_are_found_between_everything_else() {
        let fields = read(
            r#" { "hook_event_name":"Stop", "session_id" : "abc-1", "n": 12.5e3, "ok":true,
                "nested":{"cwd":"wrong","list":[1,{"message":"wrong"},"}]"]}, "none":null,
                "cwd":"C:\\code\\notch","list":["a","b,}"], "message":"hallo" }"#,
        );
        assert_eq!(fields.get("session_id"), Some("abc-1"));
        assert_eq!(fields.get("cwd"), Some(r"C:\code\notch"));
        assert_eq!(fields.get("message"), Some("hallo"));
        assert_eq!(fields.get("type"), None);
        assert_eq!(fields.get("hook_event_name"), None);
    }

    #[test]
    fn escapes_are_decoded() {
        let fields = read(r#"{"message":"a\"b\\c\/d\n\t\u00e9\ud83d\ude00\u0041"}"#);
        assert_eq!(fields.get("message"), Some("a\"b\\c/d\n\t\u{e9}\u{1f600}A"));
        // Half a pair names nothing; the rest still counts.
        let fields = read(r#"{"message":"x\ud83dy\ude00z\ud83d\u0041"}"#);
        assert_eq!(fields.get("message"), Some("x\u{fffd}y\u{fffd}z\u{fffd}A"));
    }

    #[test]
    fn a_text_is_kept_up_to_the_limit_and_reading_goes_on_after_it() {
        let long = "x".repeat(5_000);
        let payload = format!(r#"{{"message":"{long}","cwd":"C:\\x"}}"#);
        let fields = read(&payload);
        assert_eq!(fields.get("message"), Some("x".repeat(20).as_str()));
        assert_eq!(fields.whole("message"), None);
        assert_eq!(fields.whole("cwd"), Some(r"C:\x"));

        let key = "k".repeat(5_000);
        let fields = strings(&format!(r#"{{"{key}":"v","cwd":"y"}}"#), &["kkk", "cwd"], 3);
        assert_eq!(fields.get("kkk"), None);
        assert_eq!(fields.get("cwd"), Some("y"));
    }

    #[test]
    fn input_that_stops_anywhere_gives_what_was_complete_and_never_panics() {
        let whole = r#"{"session_id":"abc","skip":{"a":[1,"\u00e9"]},"cwd":"C:\\x","message":"caf\u00e9 \ud83d\ude00 ok"}"#;
        let complete = read(whole);
        assert_eq!(complete.get("message"), Some("caf\u{e9} \u{1f600} ok"));
        for cut in 0..whole.len() {
            let fields = read(&whole[..cut]);
            if let Some(id) = fields.get("session_id") {
                assert!("abc".starts_with(id));
            }
            // Half an id is not an id.
            if let Some(id) = fields.whole("session_id") {
                assert_eq!(id, "abc");
            }
            if let Some(message) = fields.get("message") {
                let message = message.trim_end_matches('\u{fffd}');
                assert!(
                    "caf\u{e9} \u{1f600} ok".starts_with(message),
                    "{cut}: {message}"
                );
            }
            // A field counts from the moment its text has begun.
            assert_eq!(
                fields.get("cwd").is_some(),
                cut > whole.find("\"C:").unwrap()
            );
        }
    }

    #[test]
    fn what_is_not_an_object_of_fields_gives_nothing() {
        for payload in [
            "",
            "   ",
            "null",
            "[]",
            "\"session_id\"",
            "session_id=abc",
            "[{\"session_id\":\"abc\"}]",
            "{session_id:\"abc\"}",
            "{'session_id':'abc'}",
            "{\"session_id\" \"abc\"}",
            "{\"session_id\":abc}",
            "{\"session_id\":[\"abc\"]}",
            "{\"session_id\":{\"session_id\":\"abc\"}}",
            "{\"session_id\\q\":\"abc\"}",
            "\0{\"session_id\":\"abc\"}",
        ] {
            assert_eq!(read(payload), Fields::default(), "{payload}");
        }
    }

    #[test]
    fn a_bad_escape_ends_the_reading_and_keeps_what_came_before() {
        let fields = read(r#"{"session_id":"abc","message":"bad \q escape","cwd":"C:\\x"}"#);
        assert_eq!(fields.get("session_id"), Some("abc"));
        assert_eq!(fields.get("message"), None);
        assert_eq!(fields.get("cwd"), None);
    }

    #[test]
    fn of_a_key_that_comes_twice_the_first_counts() {
        let fields = read(r#"{"cwd":"first","cwd":"second"}"#);
        assert_eq!(fields.get("cwd"), Some("first"));
    }

    #[test]
    fn a_byte_order_mark_and_odd_spacing_do_not_matter() {
        let fields = read("\u{feff}\r\n{\t\"type\"\n:\r\n\"x\"\n,\n\"cwd\":\"y\"}\n");
        assert_eq!(fields.get("type"), Some("x"));
        assert_eq!(fields.get("cwd"), Some("y"));
    }

    #[test]
    fn deep_nesting_and_huge_input_are_just_skipped() {
        let deep = format!(
            r#"{{"skip":{}1{},"cwd":"here"}}"#,
            "[".repeat(100_000),
            "]".repeat(100_000)
        );
        assert_eq!(read(&deep).get("cwd"), Some("here"));
        let unbalanced = format!(r#"{{"skip":{},"cwd":"here"}}"#, "]".repeat(1_000));
        assert_eq!(read(&unbalanced).get("cwd"), Some("here"));
    }
}
