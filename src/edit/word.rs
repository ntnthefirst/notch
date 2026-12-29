//! Words, for moving and deleting by word and for selecting one.
//!
//! A text is seen as runs of four kinds: letters and digits, blank space,
//! everything else (punctuation, symbols, emoji), and line breaks. An
//! apostrophe between two letters belongs to the word, so `zo'n`, `auto's`
//! and `don't` are one word each. A hyphen does not: `e-mail` is two words,
//! as it is in every Windows text field.
//!
//! Moving by word follows Windows: forward lands on the start of the next
//! word, backward on the start of the word before the caret. A line break
//! is a stop of its own, so the caret never skips an empty line.

use std::ops::Range;

use super::cluster;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Word,
    Space,
    Other,
    Break,
}

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The kind of the character that starts at `at`.
fn class_at(text: &str, at: usize) -> Option<Class> {
    let c = text.get(at..)?.chars().next()?;
    Some(match c {
        '\n' | '\r' => Class::Break,
        c if c.is_whitespace() => Class::Space,
        c if is_letter(c) => Class::Word,
        '\'' | '\u{2019}' if inside_word(text, at, c) => Class::Word,
        _ => Class::Other,
    })
}

/// Whether the apostrophe at `at` has a letter on both sides.
fn inside_word(text: &str, at: usize, apostrophe: char) -> bool {
    let before = text[..at].chars().next_back();
    let after = text[at + apostrophe.len_utf8()..].chars().next();
    before.is_some_and(is_letter) && after.is_some_and(is_letter)
}

/// The kind of the character that ends at `at`.
fn class_before(text: &str, at: usize) -> Option<Class> {
    if at == 0 {
        return None;
    }
    class_at(text, cluster::prev(text, at))
}

/// Steps forward over characters of one kind.
fn skip_forward(text: &str, mut at: usize, class: Class) -> usize {
    while class_at(text, at) == Some(class) {
        at = cluster::next(text, at);
    }
    at
}

/// Steps backward over characters of one kind.
fn skip_backward(text: &str, mut at: usize, class: Class) -> usize {
    while class_before(text, at) == Some(class) {
        at = cluster::prev(text, at);
    }
    at
}

/// Where the next word starts, seen from `at`.
pub(super) fn next_start(text: &str, at: usize) -> usize {
    match class_at(text, at) {
        None => text.len(),
        Some(Class::Break) => cluster::next(text, at),
        Some(Class::Space) => skip_forward(text, at, Class::Space),
        Some(class) => {
            let end = skip_forward(text, at, class);
            skip_forward(text, end, Class::Space)
        }
    }
}

/// Where the word before `at` starts.
pub(super) fn prev_start(text: &str, at: usize) -> usize {
    if class_before(text, at) == Some(Class::Break) {
        return cluster::prev(text, at);
    }
    let end = skip_backward(text, at, Class::Space);
    match class_before(text, end) {
        None | Some(Class::Break) => end,
        Some(class) => skip_backward(text, end, class),
    }
}

/// The word to select for a double click at `at`: the word that touches
/// the place, or else the blank space or the single symbol there.
pub(super) fn around(text: &str, at: usize) -> Range<usize> {
    let at = cluster::floor(text, at);
    let after = class_at(text, at).filter(|class| *class != Class::Break);
    let before = class_before(text, at).filter(|class| *class != Class::Break);
    // A click on the last letter of a word often lands just behind it.
    let (class, forward) = match (after, before) {
        (Some(Class::Word), _) => (Class::Word, true),
        (_, Some(Class::Word)) => (Class::Word, false),
        (Some(class), _) => (class, true),
        (None, Some(class)) => (class, false),
        (None, None) => return at..at,
    };
    if class == Class::Other {
        return if forward {
            at..cluster::next(text, at)
        } else {
            cluster::prev(text, at)..at
        };
    }
    skip_backward(text, at, class)..skip_forward(text, at, class)
}

#[cfg(test)]
mod tests;
