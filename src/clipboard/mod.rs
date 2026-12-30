//! The clipboard page's logic: what may be recorded, what an item is, how
//! it is found again and what a paste puts back.
//!
//! Everything here is plain data and pure functions. Listening to the
//! clipboard and writing to it belong to the Windows side, which hands in
//! what it saw and carries out what comes back. The two meet in [`port`],
//! whose real implementation only passes each call on, and [`listener`]
//! ties the history to the window where Windows reports a change.
//!
//! The history lives in memory only: no type here can be written to disk.
//! Types that hold clipboard text keep it out of their `Debug` output, so
//! content cannot reach a log or an error message by accident.

pub mod calc;
pub mod classify;
pub mod dib;
pub mod formats;
pub mod history;
pub mod item;
pub mod keys;
pub mod listener;
pub mod outgoing;
pub mod paste;
pub mod pixels;
pub mod port;
pub mod privacy;
pub mod search;
pub mod suggest;
pub mod watch;
pub mod wire;

/// The start of a text, at most `max_bytes` long and cut between two
/// characters.
fn head(text: &str, max_bytes: usize) -> &str {
    let mut end = max_bytes.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::head;

    #[test]
    fn the_head_of_a_text_never_splits_a_character() {
        assert_eq!(head("abc", 2), "ab");
        assert_eq!(head("abc", 3), "abc");
        assert_eq!(head("abc", 99), "abc");
        assert_eq!(head("", 4), "");
        assert_eq!(head("a\u{e9}b", 2), "a");
        assert_eq!(head("a\u{e9}b", 3), "a\u{e9}");
        assert_eq!(head("\u{1f600}", 3), "");
        assert_eq!(head("\u{1f600}", 4), "\u{1f600}");
    }
}
