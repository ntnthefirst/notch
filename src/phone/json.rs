//! The little JSON the phone page needs, written by hand.

use std::fmt::Write;

/// A JSON string literal, quotes included. Besides what JSON requires, the
/// characters that could end a script block or a line of JavaScript are
/// escaped too, so the result is also safe inside the page itself.
pub fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || matches!(c, '<' | '>' | '&' | '\u{2028}' | '\u{2029}') => {
                // Writing to a string cannot fail.
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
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
    let entries: Vec<String> = files
        .iter()
        .map(|file| {
            let name = string(file.name);
            format!(r#"{{"id":{},"name":{name},"size":{}}}"#, file.id, file.size)
        })
        .collect();
    format!(r#"{{"files":[{}]}}"#, entries.join(","))
}

/// The answer to an upload: the name the file was saved under.
pub fn saved(name: &str) -> String {
    format!(r#"{{"name":{}}}"#, string(name))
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
}
