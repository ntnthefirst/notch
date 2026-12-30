//! Positions for DirectWrite, which counts in UTF-16 code units where the
//! app counts in bytes of UTF-8.

/// How many UTF-16 code units stand before the byte offset `index`. A place
/// inside a code point counts as its start.
pub(super) fn to_utf16(text: &str, index: usize) -> usize {
    let mut end = index.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].encode_utf16().count()
}

/// The byte offset that has `units` UTF-16 code units before it. A place
/// between the two halves of a surrogate pair counts as the start of the
/// pair, and one past the end as the end.
pub(super) fn from_utf16(text: &str, units: usize) -> usize {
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
    fn accents_and_pictographs_count_differently() {
        // The accented letter is two bytes and one unit; the face is four
        // bytes and two units.
        let text = "\u{e9}\u{1f600}n";
        for (bytes, units) in [(0, 0), (2, 1), (6, 3), (7, 4)] {
            assert_eq!(to_utf16(text, bytes), units);
            assert_eq!(from_utf16(text, units), bytes);
        }
        // Inside a character counts as its start.
        assert_eq!(to_utf16(text, 4), 1);
        assert_eq!(from_utf16(text, 2), 2);
    }

    #[test]
    fn places_past_the_end_count_as_the_end() {
        assert_eq!(to_utf16("ab", 99), 2);
        assert_eq!(from_utf16("ab", 99), 2);
        assert_eq!(from_utf16("", 3), 0);
    }
}
