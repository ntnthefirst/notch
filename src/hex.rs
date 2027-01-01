//! Bytes as digits, for sealed secrets inside a file of plain text.

pub fn encode(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The bytes behind `digits`. Nothing for anything that is not pairs of
/// digits, and for more than `most` digits.
pub fn decode(digits: &str, most: usize) -> Option<Vec<u8>> {
    // Checked here, because the parser of numbers would take a sign too.
    let all_digits = digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    if digits.len() > most || digits.len() % 2 != 0 || !all_digits {
        return None;
    }
    (0..digits.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&digits[at..at + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_come_back_from_their_digits() {
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(decode(&encode(&bytes), 512), Some(bytes));
        assert_eq!(encode(&[0, 15, 16, 255]), "000f10ff");
        assert_eq!(decode("", 0), Some(Vec::new()));
        for bad in ["0", "0g", "+1", "\u{e9}", "0x10"] {
            assert_eq!(decode(bad, 512), None, "{bad}");
        }
        assert_eq!(decode("0000", 2), None);
    }
}
