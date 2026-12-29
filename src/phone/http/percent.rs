//! Percent-encoding, as links and header values use it.

use std::fmt::Write;

/// Decodes `%XX` escapes. `None` when an escape is cut short or not
/// hexadecimal, or when the result is not UTF-8.
pub fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((first, tail)) = rest.split_first() {
        if *first == b'%' {
            let (high, low) = (hex(*tail.first()?)?, hex(*tail.get(1)?)?);
            bytes.push(high << 4 | low);
            rest = &tail[2..];
        } else {
            bytes.push(*first);
            rest = tail;
        }
    }
    String::from_utf8(bytes).ok()
}

fn hex(digit: u8) -> Option<u8> {
    char::from(digit).to_digit(16).map(|value| value as u8)
}

/// Encodes everything except letters, digits and `-._~`, which are safe in
/// every part of a link and in a header value.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            // Writing to a string cannot fail.
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_are_decoded_and_the_rest_is_kept() {
        assert_eq!(decode("photo.jpg").as_deref(), Some("photo.jpg"));
        assert_eq!(decode("a%20b%2Fc").as_deref(), Some("a b/c"));
        assert_eq!(decode("%e6%97%A5").as_deref(), Some("日"));
        // A plus is not a space outside form data.
        assert_eq!(decode("a+b").as_deref(), Some("a+b"));
        assert_eq!(decode("").as_deref(), Some(""));
    }

    #[test]
    fn broken_escapes_are_refused() {
        for text in ["%", "%2", "abc%", "%zz", "%2g", "%-1", "% 20", "%%"] {
            assert_eq!(decode(text), None, "{text:?}");
        }
    }

    #[test]
    fn bytes_that_are_not_utf8_are_refused() {
        assert_eq!(decode("%ff"), None);
        assert_eq!(decode("%e6%97"), None);
        assert_eq!(decode("%c0%af"), None);
    }

    #[test]
    fn decoding_happens_once() {
        assert_eq!(decode("%252e%252e").as_deref(), Some("%2e%2e"));
    }

    #[test]
    fn encoding_leaves_only_safe_characters() {
        assert_eq!(encode("photo-1_final.v2~.jpg"), "photo-1_final.v2~.jpg");
        assert_eq!(encode("a b/c\"d\r\n"), "a%20b%2Fc%22d%0D%0A");
        assert_eq!(encode("日"), "%E6%97%A5");
        let text = "Foto été (2) & co.jpg";
        assert_eq!(decode(&encode(text)).as_deref(), Some(text));
    }
}
