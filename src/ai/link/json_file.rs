//! A JSON settings file of another program: reading it strictly and
//! writing it back the way it was laid out.
//!
//! Keys keep their order and numbers their spelling. Reading is strict on
//! purpose: a file with comments or a key given twice is one this code
//! does not fully understand, and what is not understood is not rewritten.

use super::file::FileError;
use crate::json::{self, Object, Value};

/// How the file was laid out around its content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shape {
    bom: bool,
    crlf: bool,
    final_newline: bool,
}

const BOM: &str = "\u{feff}";

/// Reads the settings. No file, or an empty one, is settings without
/// anything in them.
pub(super) fn parse(bytes: Option<&[u8]>) -> Result<(Value, Shape), FileError> {
    let text = std::str::from_utf8(bytes.unwrap_or_default()).map_err(|_| FileError::Unreadable)?;
    let (bom, text) = match text.strip_prefix(BOM) {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    if text.trim().is_empty() {
        let shape = Shape {
            bom,
            crlf: text.contains("\r\n"),
            final_newline: true,
        };
        return Ok((Value::Object(Object::new()), shape));
    }
    let shape = Shape {
        bom,
        crlf: text.contains("\r\n"),
        final_newline: text.ends_with('\n'),
    };
    match json::parse(text) {
        Ok(settings @ Value::Object(_)) => Ok((settings, shape)),
        _ => Err(FileError::Unreadable),
    }
}

/// Writes the settings out in the layout they came in.
pub(super) fn render(settings: &Value, shape: Shape) -> Vec<u8> {
    let mut text = String::new();
    if shape.bom {
        text.push_str(BOM);
    }
    text.push_str(&json::to_pretty(settings));
    if shape.final_newline {
        text.push('\n');
    }
    if shape.crlf {
        text = text.replace('\n', "\r\n");
    }
    text.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(text: &str) -> String {
        let (settings, shape) = parse(Some(text.as_bytes())).unwrap();
        String::from_utf8(render(&settings, shape)).unwrap()
    }

    #[test]
    fn a_file_in_the_usual_layout_comes_back_byte_for_byte() {
        for text in [
            "{}",
            "{}\n",
            "{\n  \"b\": 1,\n  \"a\": [\n    1.50,\n    1e3,\n    123456789012345678901234567890\n  ],\n  \"c\": {\n    \"d\": null\n  }\n}\n",
            "{\r\n  \"theme\": \"dark\",\r\n  \"n\": -0.0\r\n}\r\n",
            "\u{feff}{\n  \"a\": \"caf\u{e9}\"\n}",
        ] {
            assert_eq!(round_trip(text), text);
        }
    }

    #[test]
    fn another_layout_keeps_its_content_order_and_line_ends() {
        let text = "{\"z\":1,\t\"a\":{\"k\":[true,false]},\r\n\"m\":\"x\"}";
        assert_eq!(
            round_trip(text),
            "{\r\n  \"z\": 1,\r\n  \"a\": {\r\n    \"k\": [\r\n      true,\r\n      false\r\n    ]\r\n  },\r\n  \"m\": \"x\"\r\n}"
        );
    }

    #[test]
    fn no_file_and_an_empty_file_are_empty_settings() {
        for bytes in [
            None,
            Some(&b""[..]),
            Some(&b"  \n"[..]),
            Some(&b"\xef\xbb\xbf"[..]),
        ] {
            let (settings, shape) = parse(bytes).unwrap();
            assert_eq!(settings, Value::Object(Object::new()));
            let written = render(&settings, shape);
            assert!(written.ends_with(b"{}\n"));
        }
    }

    #[test]
    fn what_is_not_plainly_a_settings_object_is_not_touched() {
        for text in [
            "[]",
            "null",
            "\"text\"",
            "{",
            "{\"a\":1,}",
            "{\"a\":1} extra",
            "// comment\n{}",
            "{\"a\":1, /* c */ \"b\":2}",
            "{\"a\":1,\"a\":2}",
            "{'a':1}",
        ] {
            assert_eq!(
                parse(Some(text.as_bytes())).unwrap_err(),
                FileError::Unreadable,
                "{text}"
            );
        }
        assert_eq!(
            parse(Some(&b"{\"a\":\"\xff\"}"[..])).unwrap_err(),
            FileError::Unreadable
        );
    }
}
