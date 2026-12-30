//! The little JSON the phone page gets: its shapes, written by the app's
//! one JSON writer.

use std::fmt::Write;

use crate::json::{Object, Value, to_compact};

/// A JSON string literal, quotes included, that is also safe inside the
/// page itself.
pub fn string(text: &str) -> String {
    for_page(&Value::from(text))
}

/// One file in the list a phone can download from.
pub struct Listed<'a> {
    /// Position in the list of offered files, which is all a download
    /// request may name.
    pub id: usize,
    pub name: &'a str,
    pub size: u64,
}

/// The list of offered files, as the page fetches it.
pub fn file_list(files: &[Listed<'_>]) -> String {
    let entries: Vec<Value> = files
        .iter()
        .map(|file| {
            let mut entry = Object::new();
            entry.insert("id", file.id as u64);
            entry.insert("name", file.name);
            entry.insert("size", file.size);
            Value::from(entry)
        })
        .collect();
    let mut list = Object::new();
    list.insert("files", entries);
    for_page(&Value::from(list))
}

/// The answer to an upload: the name the file was saved under.
pub fn saved(name: &str) -> String {
    let mut answer = Object::new();
    answer.insert("name", name);
    for_page(&Value::from(answer))
}

/// The value on one line, with every character escaped that could end a
/// script block or a line of JavaScript, so the text can also stand in the
/// page itself. JSON does not ask for that; a browser does.
///
/// On one line those characters can only be inside a string, where a
/// `\u` escape means the same character.
fn for_page(value: &Value) -> String {
    let json = to_compact(value);
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_control() || matches!(c, '<' | '>' | '&' | '\u{2028}' | '\u{2029}') {
            // Writing to a string cannot fail.
            let _ = write!(out, "\\u{:04x}", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_only_quoted() {
        assert_eq!(string("photo.jpg"), r#""photo.jpg""#);
        assert_eq!(string(""), r#""""#);
        assert_eq!(string("Foto été 日本語"), "\"Foto été 日本語\"");
    }

    #[test]
    fn quotes_backslashes_and_control_characters_are_escaped() {
        assert_eq!(string(r#"a"b\c"#), r#""a\"b\\c""#);
        assert_eq!(string("a\nb\rc\td"), r#""a\nb\rc\td""#);
        assert_eq!(string("\u{0}\u{1f}\u{7f}"), r#""\u0000\u001f\u007f""#);
    }

    #[test]
    fn a_name_cannot_break_out_of_a_script_block() {
        let hostile = "</script><script>alert(1)</script>&\u{2028}";
        let escaped = string(hostile);
        assert!(!escaped.contains('<'));
        assert!(!escaped.contains('>'));
        assert!(!escaped.contains('&'));
        assert!(!escaped.contains('\u{2028}'));
        assert!(escaped.starts_with(r#""\u003c/script\u003e"#));
    }

    #[test]
    fn the_file_list_keeps_ids_names_and_sizes() {
        let files = [
            Listed {
                id: 0,
                name: "a.txt",
                size: 12,
            },
            Listed {
                id: 3,
                name: "say \"hi\".png",
                size: u64::MAX,
            },
        ];
        assert_eq!(
            file_list(&files),
            r#"{"files":[{"id":0,"name":"a.txt","size":12},{"id":3,"name":"say \"hi\".png","size":18446744073709551615}]}"#
        );
        assert_eq!(file_list(&[]), r#"{"files":[]}"#);
    }

    #[test]
    fn the_upload_answer_names_the_saved_file() {
        assert_eq!(saved("photo (2).jpg"), r#"{"name":"photo (2).jpg"}"#);
    }

    #[test]
    fn what_the_page_fetches_is_escaped_like_what_stands_in_it() {
        let name = "Tom & <Jerry>\u{7f}.mp4";
        let escaped = r"Tom \u0026 \u003cJerry\u003e\u007f.mp4";
        assert_eq!(saved(name), format!(r#"{{"name":"{escaped}"}}"#));
        let files = [Listed {
            id: 1,
            name,
            size: 2,
        }];
        assert_eq!(
            file_list(&files),
            format!(r#"{{"files":[{{"id":1,"name":"{escaped}","size":2}}]}}"#)
        );
    }

    #[test]
    fn every_answer_is_json_that_reads_back_as_what_went_in() {
        let name = "a\"b\\c\n</script>&\u{2028}\u{8}\u{c}\u{85}";
        let read = crate::json::parse(&saved(name)).unwrap();
        assert_eq!(read.lookup("name").and_then(Value::as_str), Some(name));
        let read = crate::json::parse(&string(name)).unwrap();
        assert_eq!(read.as_str(), Some(name));
    }
}
