//! Where a caret may stand: between characters as a reader sees them.
//!
//! One character on screen can be several code points: an `e` with a loose
//! accent, a flag, a family of four, a Windows line end. A caret inside one
//! of those would let a keystroke tear it apart, so every position the
//! editing model hands out is checked here first.
//!
//! The rules are those of Unicode's extended grapheme clusters, as far as
//! they go without the full tables (see [`super::marks`] for what the
//! tables cover). Two neighbouring code points stay together when:
//!
//! 1. they are a carriage return and a line feed, in that order;
//! 2. the second is a mark, a variation selector, a joiner, a skin tone, a
//!    keycap or a tag, and the first is not a control character;
//! 3. the first is a joiner, the second a pictograph, and a pictograph
//!    stands before the joiner, with nothing but marks between;
//! 4. both are regional indicators and the first is the odd one of its
//!    run, so flags pair up from the left;
//! 5. they are Korean letters that form one syllable: a lead before a lead,
//!    vowel or syllable, a vowel or open syllable before a vowel or tail,
//!    a tail or closed syllable before a tail.
//!
//! A control character, such as a tab or a line break, always stands
//! alone, whatever follows it.
//!
//! All positions are byte offsets into UTF-8 text.

use super::marks::{self, JOINER, Jamo};

/// Whether a caret may stand at `at`.
pub fn is_boundary(text: &str, at: usize) -> bool {
    if at == 0 || at == text.len() {
        return true;
    }
    if !text.is_char_boundary(at) {
        // Also covers a position past the end.
        return false;
    }
    let (before, after) = text.split_at(at);
    match (before.chars().next_back(), after.chars().next()) {
        (Some(first), Some(second)) => !joined(before, first, second),
        _ => true,
    }
}

/// The first place after `at` where a caret may stand: the end of the
/// character that starts at or around `at`.
pub fn next(text: &str, at: usize) -> usize {
    let mut index = at;
    while index < text.len() {
        index += 1;
        if is_boundary(text, index) {
            return index;
        }
    }
    text.len()
}

/// The last place before `at` where a caret may stand.
pub fn prev(text: &str, at: usize) -> usize {
    let mut index = at.min(text.len());
    while index > 0 {
        index -= 1;
        if is_boundary(text, index) {
            return index;
        }
    }
    0
}

/// `at` itself when a caret may stand there, or else the nearest such
/// place before it.
pub fn floor(text: &str, at: usize) -> usize {
    if at >= text.len() {
        text.len()
    } else if is_boundary(text, at) {
        at
    } else {
        prev(text, at)
    }
}

/// `at` itself when a caret may stand there, or else the nearest such
/// place after it.
pub fn ceil(text: &str, at: usize) -> usize {
    if at >= text.len() {
        text.len()
    } else if is_boundary(text, at) {
        at
    } else {
        next(text, at)
    }
}

/// Whether `first` and `second` are parts of one character. `before` is the
/// text up to and including `first`.
fn joined(before: &str, first: char, second: char) -> bool {
    if first == '\r' && second == '\n' {
        return true;
    }
    if marks::is_control(first) || marks::is_control(second) {
        return false;
    }
    if marks::extends(second) || syllable(first, second) {
        return true;
    }
    if first == JOINER && marks::is_pictograph(second) {
        return pictograph_before_joiner(before);
    }
    if marks::is_regional(first) && marks::is_regional(second) {
        let run = before
            .chars()
            .rev()
            .take_while(|c| marks::is_regional(*c))
            .count();
        return run % 2 == 1;
    }
    false
}

/// Whether the joiner that ends `before` follows a pictograph, with
/// nothing but marks between them.
fn pictograph_before_joiner(before: &str) -> bool {
    before
        .chars()
        .rev()
        .skip(1)
        .find(|c| *c == JOINER || !marks::extends(*c))
        .is_some_and(marks::is_pictograph)
}

fn syllable(first: char, second: char) -> bool {
    use Jamo::{Closed, Lead, Open, Tail, Vowel};
    matches!(
        (marks::jamo(first), marks::jamo(second)),
        (Some(Lead), Some(Lead | Vowel | Open | Closed))
            | (Some(Vowel | Open), Some(Vowel | Tail))
            | (Some(Tail | Closed), Some(Tail))
    )
}

#[cfg(test)]
mod tests;
