//! Text as Windows hands it back: UTF-16 in a buffer of a fixed size,
//! closed with a null.

/// The text in `units` up to its closing null, or all of it when there is
/// none. What is not text becomes the replacement character.
pub fn until_null(units: &[u16]) -> String {
    let length = units
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..length])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn text_ends_at_its_first_null() {
        assert_eq!(
            until_null(&units("Romance Standard Time\0\0\0")),
            "Romance Standard Time"
        );
        assert_eq!(until_null(&units("one\0two\0")), "one");
        assert_eq!(until_null(&units("\0rest")), "");
        assert_eq!(until_null(&[0, 65]), "");
    }

    #[test]
    fn a_buffer_without_a_null_is_text_to_its_end() {
        assert_eq!(until_null(&units("WinSta0")), "WinSta0");
        assert_eq!(until_null(&[]), "");
    }

    #[test]
    fn half_a_character_becomes_the_replacement_character() {
        assert_eq!(until_null(&[0x0041, 0xd800, 0x0042, 0]), "A\u{fffd}B");
    }
}
