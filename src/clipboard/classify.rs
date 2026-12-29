//! Tells what a copied text is.
//!
//! A text gets exactly one kind. The checks run in a fixed order and the
//! first one that fits wins:
//!
//! 1. colour
//! 2. link
//! 3. date or time
//! 4. calculation
//! 5. postal address
//! 6. code
//! 7. plain text
//!
//! The order goes from the strictest shape to the loosest. A colour and a
//! link have a notation of their own that nothing else shares. A date goes
//! before a calculation, so that `2026-12-29` is a day and not a
//! subtraction. The first five take the whole text or nothing, so a
//! sentence that merely mentions a link or a date stays text. Code is a
//! guess and comes last, where it can only take what nothing else claimed.

pub mod address;
pub mod code;
pub mod colour;
pub mod datetime;
pub mod link;

#[cfg(test)]
mod tests;

use super::calc::{self, Outcome};
use super::item::Kind;

/// Marks that also write a date, a phone number, a size or a range. They
/// mean a sum only when they stand free between their numbers.
const SHARED_MARKS: [char; 6] = ['-', '\u{2212}', '\u{2013}', '/', 'x', 'X'];

/// The kind of a copied text.
pub fn classify(text: &str) -> Kind {
    if colour::parse(text).is_some() {
        Kind::Colour
    } else if link::parse(text).is_some() {
        Kind::Link
    } else if datetime::parse(text).is_some() {
        Kind::DateTime
    } else if calculation(text).is_some() {
        Kind::Calculation
    } else if address::parse(text).is_some() {
        Kind::Address
    } else if code::is_code(text) {
        Kind::Code
    } else {
        Kind::Text
    }
}

/// The answer to a text that was meant as a sum.
///
/// Working out is not enough: `24/7`, `10-3`, `1920x1080` and
/// `555 123-4567` all work out, and none of them asks for an answer.
pub fn calculation(text: &str) -> Option<Outcome> {
    let outcome = calc::evaluate(text).ok()?;
    (outcome.operations > 0 && shows_intent(text.trim())).then_some(outcome)
}

/// Whether an expression holds a sign that can only be arithmetic: any
/// operator other than the shared marks, or a shared mark with a space on
/// both sides.
fn shows_intent(text: &str) -> bool {
    let mut before = None;
    let mut chars = text.chars().peekable();
    let mut found = false;
    while let Some(c) = chars.next() {
        let after = chars.peek().copied();
        found |= if SHARED_MARKS.contains(&c) {
            before.is_some_and(char::is_whitespace) && after.is_some_and(char::is_whitespace)
        } else if c == '+' {
            // A plus in front is a sign, as in a phone number.
            before.is_some()
        } else {
            !c.is_ascii_digit() && !c.is_whitespace() && !matches!(c, '.' | ',' | '\'' | '(' | ')')
        };
        before = Some(c);
    }
    found
}
