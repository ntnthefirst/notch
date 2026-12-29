//! The serializer. Its output is stable: the same value always gives the
//! same text, so files only change where their content changed.

use std::fmt;

use super::value::{Object, Value};

/// One level of indentation in the pretty form.
const INDENT: &str = "  ";

/// The value on one line, with no spaces.
pub fn to_compact(value: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, value, None);
    out
}

/// The value over several lines, indented with two spaces. There is no line
/// break after the last line.
pub fn to_pretty(value: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, value, Some(0));
    out
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&to_compact(self))
    }
}

/// Writes a value. `level` is the indentation of the line it starts on, or
/// nothing for the compact form.
fn write_value(out: &mut String, value: &Value, level: Option<usize>) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => out.push_str(number.as_str()),
        Value::String(text) => write_string(out, text),
        Value::Array(items) => write_array(out, items, level),
        Value::Object(object) => write_object(out, object, level),
    }
}

fn write_array(out: &mut String, items: &[Value], level: Option<usize>) {
    if items.is_empty() {
        out.push_str("[]");
        return;
    }
    let inner = level.map(|level| level + 1);
    out.push('[');
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        new_line(out, inner);
        write_value(out, item, inner);
    }
    new_line(out, level);
    out.push(']');
}

fn write_object(out: &mut String, object: &Object, level: Option<usize>) {
    if object.is_empty() {
        out.push_str("{}");
        return;
    }
    let inner = level.map(|level| level + 1);
    out.push('{');
    for (index, (key, value)) in object.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        new_line(out, inner);
        write_string(out, key);
        out.push_str(if level.is_some() { ": " } else { ":" });
        write_value(out, value, inner);
    }
    new_line(out, level);
    out.push('}');
}

fn new_line(out: &mut String, level: Option<usize>) {
    if let Some(level) = level {
        out.push('\n');
        for _ in 0..level {
            out.push_str(INDENT);
        }
    }
}

fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            control if control < ' ' => {
                out.push_str(&format!("\\u{:04x}", u32::from(control)));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse;

    fn compact(text: &str) -> String {
        to_compact(&parse(text).unwrap())
    }

    #[test]
    fn the_compact_form_has_no_spaces() {
        let text = r#"{ "a" : [ 1 , true , null ] , "b" : { "c" : "d" } }"#;
        assert_eq!(compact(text), r#"{"a":[1,true,null],"b":{"c":"d"}}"#);
    }

    #[test]
    fn the_pretty_form_indents_with_two_spaces() {
        let value = parse(
            r#"{"name":"notch","sizes":[1,2],"empty":{},"none":[],"in":{"deep":[{"x":null}]}}"#,
        )
        .unwrap();
        let expected = "{
  \"name\": \"notch\",
  \"sizes\": [
    1,
    2
  ],
  \"empty\": {},
  \"none\": [],
  \"in\": {
    \"deep\": [
      {
        \"x\": null
      }
    ]
  }
}";
        assert_eq!(to_pretty(&value), expected);
    }

    #[test]
    fn scalars_look_the_same_in_both_forms() {
        for text in ["null", "true", "false", "12.50", "\"text\"", "[]", "{}"] {
            let value = parse(text).unwrap();
            assert_eq!(to_compact(&value), text);
            assert_eq!(to_pretty(&value), text);
        }
    }

    #[test]
    fn keys_are_written_in_their_own_order() {
        assert_eq!(
            compact(r#"{"zebra":1,"apple":2,"mango":3}"#),
            r#"{"zebra":1,"apple":2,"mango":3}"#
        );
    }

    #[test]
    fn numbers_are_written_exactly_as_they_were_read() {
        let text = "[0,-0,1.0,1.50,1e10,1E-2,123456789012345678901234567890,1e400]";
        assert_eq!(compact(text), text);
    }

    #[test]
    fn strings_escape_what_json_requires() {
        let value =
            Value::from("quote \" slash \\ / line\nreturn\rtab\tbell\u{7}back\u{8}feed\u{c}nul\0");
        assert_eq!(
            to_compact(&value),
            r#""quote \" slash \\ / line\nreturn\rtab\tbell\u0007back\bfeed\fnul\u0000""#
        );
    }

    #[test]
    fn text_beyond_ascii_is_written_as_it_is() {
        let value = Value::from("caf\u{e9} \u{4e2d}\u{6587} \u{1d11e} \u{7f}");
        assert_eq!(
            to_compact(&value),
            "\"caf\u{e9} \u{4e2d}\u{6587} \u{1d11e} \u{7f}\""
        );
    }

    #[test]
    fn keys_are_escaped_like_any_string() {
        let mut object = Object::new();
        object.insert("a\"b\n", 1_i64);
        assert_eq!(to_compact(&Value::from(object)), r#"{"a\"b\n":1}"#);
    }

    #[test]
    fn what_is_written_reads_back_as_the_same_value() {
        let text = concat!(
            r#"{"text":"a\u0000b\ud834\udd1e\\\"","list":[1,-2.5e3,[],{}],"#,
            r#""flag":false,"none":null}"#
        );
        let value = parse(text).unwrap();
        for written in [to_compact(&value), to_pretty(&value)] {
            let again = parse(&written).unwrap();
            assert_eq!(again, value);
            assert_eq!(to_compact(&again), to_compact(&value));
        }
    }

    #[test]
    fn writing_is_stable() {
        let value = parse(r#"{"b":[1,{"c":2}],"a":"x"}"#).unwrap();
        let once = to_pretty(&value);
        let twice = to_pretty(&parse(&once).unwrap());
        assert_eq!(once, twice);
    }

    #[test]
    fn display_is_the_compact_form() {
        let value = parse(r#"{"a": [1, 2]}"#).unwrap();
        assert_eq!(value.to_string(), r#"{"a":[1,2]}"#);
    }
}
