//! Words in headers that are not plain letters, such as
//! `=?utf-8?q?Zo=C3=AB?=`.

use super::encoding::{from_base64, from_escapes};
use crate::mail::body::shows;
use crate::mail::charset;

/// A piece of a header: plain, or encoded in a character set.
struct Coded<'a> {
    set: &'a str,
    bytes: Vec<u8>,
    /// What follows it.
    rest: &'a str,
}

/// Reads the encoded word at the start of `text`.
fn coded(text: &str) -> Option<Coded<'_>> {
    let (set, rest) = text.strip_prefix("=?")?.split_once('?')?;
    let (way, rest) = rest.split_once('?')?;
    let (word, rest) = rest.split_once("?=")?;
    let bytes = match way {
        "B" | "b" => from_base64(word.as_bytes()),
        "Q" | "q" => from_escapes(word.as_bytes(), b'=', true),
        _ => return None,
    };
    // A language may stand behind the name of the set.
    let set = set.split('*').next().unwrap_or(set);
    Some(Coded { set, bytes, rest })
}

/// The text of a header on one line, of at most `most` characters.
pub fn header_text(raw: &[u8], most: usize) -> String {
    let raw = charset::decode("", raw);
    let mut text = String::new();
    let mut rest = raw.as_str();
    // Encoded words in a row are one text: a letter can lie across two.
    let mut pending: Option<(String, Vec<u8>)> = None;
    while !rest.is_empty() {
        let start = rest.trim_start();
        if let Some(word) = coded(if pending.is_some() { start } else { rest }) {
            rest = word.rest;
            match &mut pending {
                Some((set, bytes)) if set.eq_ignore_ascii_case(word.set) => {
                    bytes.extend(word.bytes);
                }
                _ => {
                    flush(&mut pending, &mut text);
                    pending = Some((word.set.to_owned(), word.bytes));
                }
            }
            continue;
        }
        flush(&mut pending, &mut text);
        let first = rest.chars().next().map_or(0, char::len_utf8);
        let next = rest[first..].find("=?").map_or(rest.len(), |at| at + first);
        text.push_str(&rest[..next]);
        rest = &rest[next..];
    }
    flush(&mut pending, &mut text);
    let spaced = text.split_whitespace().collect::<Vec<_>>().join(" ");
    spaced.chars().filter(|c| shows(*c)).take(most).collect()
}

fn flush(pending: &mut Option<(String, Vec<u8>)>, text: &mut String) {
    if let Some((set, bytes)) = pending.take() {
        text.push_str(&charset::decode(&set, &bytes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(raw: &str) -> String {
        header_text(raw.as_bytes(), 100)
    }

    #[test]
    fn plain_headers_stay_as_they_are() {
        assert_eq!(text("Vergadering om 10:00"), "Vergadering om 10:00");
        assert_eq!(text("  a \r\n\tb  "), "a b");
        assert_eq!(text("1 =? 2"), "1 =? 2");
        assert_eq!(header_text("Zo\u{eb}".as_bytes(), 2), "Zo");
        assert_eq!(header_text(b"Zo\xeb", 9), "Zo\u{eb}");
    }

    #[test]
    fn encoded_words_are_read_and_join_up() {
        assert_eq!(text("=?utf-8?Q?Zo=C3=AB_de_Wit?="), "Zo\u{eb} de Wit");
        assert_eq!(text("=?UTF-8?B?Wm/Dqw==?= <b>"), "Zo\u{eb} <b>");
        assert_eq!(
            text("Re: =?iso-8859-1?q?caf=E9?= open"),
            "Re: caf\u{e9} open"
        );
        // A letter of two bytes that is cut in two.
        assert_eq!(text("=?utf-8?q?Zo=C3?=\r\n =?utf-8?q?=AB?="), "Zo\u{eb}");
    }

    #[test]
    fn what_would_turn_the_text_around_is_left_out() {
        assert_eq!(text("a\u{202e}b\u{200b}c\u{7}d"), "abcd");
    }
}
