//! Positions for the side that counts in UTF-16.
//!
//! The editing model counts in bytes of UTF-8. DirectWrite and the Windows
//! input method count in UTF-16 code units. These two functions translate
//! a position in one text from one count to the other.

/// How many UTF-16 code units stand before the byte offset `index`. A
/// place inside a code point counts as its start.
pub fn to_utf16(text: &str, index: usize) -> usize {
    let mut end = index.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].encode_utf16().count()
}

/// The byte offset that has `units` UTF-16 code units before it. A place
/// between the two halves of a surrogate pair counts as the start of the
/// pair, and one past the end as the end.
pub fn from_utf16(text: &str, units: usize) -> usize {
    let mut seen = 0;
    for (at, c) in text.char_indices() {
        if seen + c.len_utf16() > units {
            return at;
        }
        seen += c.len_utf16();
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_counts_the_same_either_way() {
        for index in 0..=5 {
            assert_eq!(to_utf16("hallo", index), index);
            assert_eq!(from_utf16("hallo", index), index);
        }
    }

    #[test]
    fn accents_and_emoji_count_differently() {
        // é is two bytes and one unit; the smiley four bytes and two units.
        let text = "é\u{1f600}n";
        let pairs = [(0, 0), (2, 1), (6, 3), (7, 4)];
        for (bytes, units) in pairs {
            assert_eq!(to_utf16(text, bytes), units);
            assert_eq!(from_utf16(text, units), bytes);
        }
    }

    #[test]
    fn places_inside_a_character_count_as_its_start() {
        let text = "é\u{1f600}n";
        assert_eq!(to_utf16(text, 1), 0);
        for inside in 3..6 {
            assert_eq!(to_utf16(text, inside), 1);
        }
        // Between the two halves of the smiley.
        assert_eq!(from_utf16(text, 2), 2);
    }

    #[test]
    fn places_past_the_end_count_as_the_end() {
        assert_eq!(to_utf16("ab", 99), 2);
        assert_eq!(from_utf16("ab", 99), 2);
        assert_eq!(to_utf16("", 0), 0);
        assert_eq!(from_utf16("", 3), 0);
    }

    #[test]
    fn every_position_survives_the_round_trip() {
        let text = "Zo'n e\u{301}e\u{301}n \u{1f468}\u{200d}\u{1f469}\r\nklaar";
        for (index, _) in text.char_indices() {
            assert_eq!(from_utf16(text, to_utf16(text, index)), index);
        }
        assert_eq!(to_utf16(text, text.len()), text.encode_utf16().count());
    }
}
