//! Names for the parts of a page.

/// The name of one element. It is the same in every frame, so the pointer,
/// the keyboard, animations and a screen reader all know that the button
/// drawn now is the button drawn a moment ago.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(u64);

/// The start and the multiplier of the FNV-1a hash.
const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

impl Id {
    /// The id for a name written in the code, such as `"media.play"`. It
    /// is worked out at compile time when used in a constant.
    pub const fn new(name: &str) -> Self {
        Self(hash(OFFSET, name.as_bytes()))
    }

    /// The id of words that go by nothing but themselves. Whatever they
    /// are, also when the user wrote them, it is not the id of something
    /// named in the code.
    pub const fn of_words(words: &str) -> Self {
        Self::new("words").child(words)
    }

    /// The id of a named part of this element.
    pub const fn child(self, name: &str) -> Self {
        // A byte that no name contains keeps "a" + "bc" apart from
        // "ab" + "c".
        Self(hash(hash(self.0, &[0xff]), name.as_bytes()))
    }

    /// The id of the part with number `index` of this element: a row of a
    /// list, a segment of a segmented control.
    pub const fn item(self, index: u64) -> Self {
        Self(hash(hash(self.0, &[0xfe]), &index.to_le_bytes()))
    }

    /// The id as a number, for whoever has to hand it to Windows.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

const fn hash(mut state: u64, bytes: &[u8]) -> u64 {
    let mut at = 0;
    while at < bytes.len() {
        state ^= bytes[at] as u64;
        state = state.wrapping_mul(PRIME);
        at += 1;
    }
    state
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const PLAY: Id = Id::new("media.play");

    #[test]
    fn the_same_name_is_the_same_id() {
        assert_eq!(PLAY, Id::new("media.play"));
        assert_ne!(PLAY, Id::new("media.pause"));
        assert_ne!(Id::new(""), Id::new(" "));
    }

    #[test]
    fn words_are_not_mistaken_for_what_the_code_names() {
        assert_eq!(Id::of_words("Lunch"), Id::of_words("Lunch"));
        assert_ne!(Id::of_words("Lunch"), Id::of_words("lunch"));
        assert_ne!(Id::of_words("media.play"), PLAY);
        assert_ne!(Id::of_words(""), Id::new("words"));
    }

    #[test]
    fn parts_differ_from_their_owner_and_from_each_other() {
        let list = Id::new("notes.list");
        let mut seen = HashSet::from([list]);
        for index in 0..500 {
            assert!(seen.insert(list.item(index)), "row {index}");
        }
        assert!(seen.insert(list.child("more")));
        assert!(seen.insert(list.child("less")));
        assert_eq!(list.item(7), list.item(7));
    }

    #[test]
    fn where_a_name_is_split_matters() {
        assert_ne!(Id::new("a").child("bc"), Id::new("ab").child("c"));
        assert_ne!(Id::new("ab"), Id::new("a").child("b"));
        assert_ne!(Id::new("a").item(1).item(2), Id::new("a").item(2).item(1));
    }
}
