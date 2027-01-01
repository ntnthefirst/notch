//! The ways bytes are written as plain letters.

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn to_base64(bytes: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let at = |index: usize| u32::from(chunk.get(index).copied().unwrap_or(0));
        let bits = at(0) << 16 | at(1) << 8 | at(2);
        for place in 0..4 {
            let letter = LETTERS[(bits >> (18 - 6 * place) & 63) as usize];
            text.push(if place > chunk.len() { b'=' } else { letter });
        }
    }
    text
}

/// What base64 stands for. Anything that is no letter of it is skipped,
/// and it ends at the first `=`.
pub(super) fn from_base64(text: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0_u32, 0);
    for letter in text.iter().take_while(|letter| **letter != b'=') {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    bytes
}

/// What text with escapes such as `=C3` or `%C3` stands for. In the words
/// of a header `_` is a space.
pub(super) fn from_escapes(text: &[u8], mark: u8, header: bool) -> Vec<u8> {
    let digit = |at: usize| char::from(*text.get(at)?).to_digit(16);
    let mut bytes = Vec::with_capacity(text.len());
    let mut at = 0;
    while let Some(&byte) = text.get(at) {
        at += 1;
        if byte == b'_' && header {
            bytes.push(b' ');
        } else if byte != mark {
            bytes.push(byte);
        } else if let (Some(high), Some(low)) = (digit(at), digit(at + 1)) {
            bytes.push((high * 16 + low) as u8);
            at += 2;
        } else {
            bytes.push(byte);
        }
    }
    bytes
}

/// Takes the line breaks out that were only put in to keep lines short.
fn unbroken(text: &[u8]) -> Vec<u8> {
    let mut whole = Vec::with_capacity(text.len());
    for line in text.split_inclusive(|byte| *byte == b'\n') {
        let words = line.trim_ascii_end();
        match words.strip_suffix(b"=") {
            Some(words) if line.ends_with(b"\n") => whole.extend_from_slice(words),
            _ => whole.extend_from_slice(line),
        }
    }
    whole
}

/// The bytes of a part, by the name of its encoding.
pub(super) fn decode(name: &str, body: &[u8]) -> Vec<u8> {
    match name.trim().to_ascii_lowercase().as_str() {
        "base64" => from_base64(body),
        "quoted-printable" => from_escapes(&unbroken(body), b'=', false),
        _ => body.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_comes_back_whole() {
        let bytes: Vec<u8> = (0..=255).collect();
        for length in [0, 1, 2, 3, 4, 255, 256] {
            let text = to_base64(&bytes[..length]);
            assert_eq!(text.len() % 4, 0);
            assert_eq!(from_base64(&text), &bytes[..length]);
        }
        assert_eq!(to_base64(b"\0jan\0geheim"), b"AGphbgBnZWhlaW0=");
        assert_eq!(from_base64(b"aGFs\r\nbG8 !"), b"hallo");
    }

    #[test]
    fn quoted_printable_loses_its_soft_breaks_and_escapes() {
        let read = |text: &[u8]| decode("Quoted-Printable", text);
        assert_eq!(
            read(b"een=\r\n regel\r\nZo=C3=AB"),
            "een regel\r\nZo\u{eb}".as_bytes()
        );
        // What is no escape stays as it is.
        assert_eq!(read(b"1=2 =ZZ ="), b"1=2 =ZZ =");
        assert_eq!(decode("8bit", b"a=20b"), b"a=20b");
    }
}
