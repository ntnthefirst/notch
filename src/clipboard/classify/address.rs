//! Postal addresses in the shapes used in Belgium, the Netherlands and the
//! United States.
//!
//! Strict on purpose. A text is an address only when it has a street with
//! a house number and a postcode with a place, and nothing else but a name
//! above or a country below. A Belgian postcode is just four digits, so
//! there the street must also read like one, or the country must be named.

mod words;

#[cfg(test)]
mod tests;

use std::fmt;

use crate::theme::clipboard::{ADDRESS_MAX_LENGTH, ADDRESS_MAX_PARTS};

/// Lines of names that may stand above the street.
const MAX_NAME_LINES: usize = 2;
/// Words a place name has at most, as in `Mont-de-l'Enclus` or `Den Haag`.
const MAX_PLACE_WORDS: usize = 4;
/// Marks that occur inside the lines of an address.
const ADDRESS_MARKS: [char; 7] = ['.', '-', '\'', '\u{2019}', '/', '#', '&'];
/// Marks that occur inside a name of a street or a place.
const NAME_MARKS: [char; 4] = ['-', '\'', '\u{2019}', '.'];

/// Which country's way of writing an address a text follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Belgian,
    Dutch,
    American,
}

/// An address somebody copied.
#[derive(Clone, PartialEq, Eq)]
pub struct Address {
    pub shape: Shape,
    query: String,
}

impl Address {
    /// The address on one line, as a map search would take it.
    pub fn query(&self) -> &str {
        &self.query
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Address({:?}, ..)", self.shape)
    }
}

/// Reads a text that is one postal address and nothing else.
pub fn parse(text: &str) -> Option<Address> {
    let text = text.trim();
    if text.len() > ADDRESS_MAX_LENGTH {
        return None;
    }
    let parts: Vec<&str> = text
        .split(['\n', ','])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() > ADDRESS_MAX_PARTS || !parts.iter().all(|part| is_address_text(part)) {
        return None;
    }
    let named = parts.last().and_then(|last| words::country(last));
    let lines = match named {
        Some(_) => &parts[..parts.len() - 1],
        None => &parts[..],
    };
    let shape = match named {
        Some(Shape::Belgian) => belgian(lines, true).then_some(Shape::Belgian),
        Some(Shape::Dutch) => dutch(lines).then_some(Shape::Dutch),
        Some(Shape::American) => american(lines).then_some(Shape::American),
        // The Dutch postcode is the most telling one, so it goes first.
        None if dutch(lines) => Some(Shape::Dutch),
        None if belgian(lines, false) => Some(Shape::Belgian),
        None if american(lines) => Some(Shape::American),
        None => None,
    }?;
    Some(Address {
        shape,
        query: parts.join(", "),
    })
}

fn is_address_text(part: &str) -> bool {
    part.chars()
        .all(|c| c.is_alphanumeric() || c == ' ' || c == '\u{a0}' || ADDRESS_MARKS.contains(&c))
}

fn tokens(line: &str) -> Vec<&str> {
    line.split_whitespace().collect()
}

/// `Damrak 1` above `1012 LG Amsterdam`, or both on one line.
fn dutch(lines: &[&str]) -> bool {
    let Some((last, above)) = lines.split_last() else {
        return false;
    };
    let tokens = tokens(last);
    let Some((at, width)) = dutch_postcode(&tokens) else {
        return false;
    };
    if !is_place(&tokens[at + width..]) {
        return false;
    }
    if at > 0 {
        return is_street(&tokens[..at]) && are_names(above);
    }
    above
        .split_last()
        .is_some_and(|(street, names)| is_street(&self::tokens(street)) && are_names(names))
}

/// Where the postcode stands and how many tokens it takes: `1012 LG` is
/// two, `1012LG` one.
fn dutch_postcode(tokens: &[&str]) -> Option<(usize, usize)> {
    let is_letters = |word: &str| word.len() == 2 && word.bytes().all(|b| b.is_ascii_uppercase());
    tokens.iter().enumerate().find_map(|(at, token)| {
        if is_four_digits(token) && tokens.get(at + 1).is_some_and(|next| is_letters(next)) {
            return Some((at, 2));
        }
        let (digits, letters) = token.split_at_checked(4)?;
        (is_four_digits(digits) && is_letters(letters)).then_some((at, 1))
    })
}

/// `Naamsestraat 22` above `3000 Leuven`. `named` says the country was
/// written below, which settles what the four digits are.
fn belgian(lines: &[&str], named: bool) -> bool {
    let Some((last, above)) = lines.split_last() else {
        return false;
    };
    let tokens = tokens(last);
    let Some((code, place)) = tokens.split_first() else {
        return false;
    };
    let prefixed = code.strip_prefix("B-").or_else(|| code.strip_prefix("BE-"));
    if !is_four_digits(prefixed.unwrap_or(code)) || !is_place(place) {
        return false;
    }
    let Some((street, names)) = above.split_last() else {
        return false;
    };
    let street = self::tokens(street);
    let sure = named || prefixed.is_some() || street.iter().any(|word| words::names_a_street(word));
    sure && is_street(&street) && are_names(names)
}

/// `1600 Pennsylvania Avenue NW` above `Washington, DC 20500`. The comma
/// makes the state and ZIP code a part of their own.
fn american(lines: &[&str]) -> bool {
    let Some((last, above)) = lines.split_last() else {
        return false;
    };
    let tokens = tokens(last);
    let [before @ .., state, zip] = tokens.as_slice() else {
        return false;
    };
    if !words::is_state(state) || !is_zip(zip) {
        return false;
    }
    if !before.is_empty() && above.is_empty() {
        // All on one line: a number, at least two words of street and one
        // of place.
        return before.len() >= 4 && is_american_street(before);
    }
    let (place_fits, above) = if before.is_empty() {
        match above.split_last() {
            Some((place, above)) => (is_place(&self::tokens(place)), above),
            None => return false,
        }
    } else {
        (is_place(before), above)
    };
    let above = match above.split_last() {
        Some((unit, rest)) if is_unit(unit) => rest,
        _ => above,
    };
    place_fits
        && above.split_last().is_some_and(|(street, names)| {
            is_american_street(&self::tokens(street)) && are_names(names)
        })
}

/// Four digits that do not start with a zero: a postcode in both Belgium
/// and the Netherlands.
fn is_four_digits(word: &str) -> bool {
    word.len() == 4 && word.bytes().all(|b| b.is_ascii_digit()) && !word.starts_with('0')
}

/// `20500` or `20500-0003`.
fn is_zip(word: &str) -> bool {
    let all_digits =
        |part: &str, length| part.len() == length && part.bytes().all(|byte| byte.is_ascii_digit());
    match word.split_once('-') {
        Some((zip, extra)) => all_digits(zip, 5) && all_digits(extra, 4),
        None => all_digits(word, 5),
    }
}

/// A word of a name: letters, with hyphens, apostrophes or a full stop.
fn is_name_word(word: &str) -> bool {
    word.chars().any(char::is_alphabetic)
        && word
            .chars()
            .all(|c| c.is_alphabetic() || NAME_MARKS.contains(&c))
}

/// A place name starts with a capital, or with an apostrophe as in
/// `'s-Hertogenbosch`.
fn is_place(words: &[&str]) -> bool {
    let starts_right = words
        .first()
        .and_then(|word| word.chars().next())
        .is_some_and(|first| first.is_uppercase() || matches!(first, '\'' | '\u{2019}'));
    starts_right && words.len() <= MAX_PLACE_WORDS && words.iter().all(|word| is_name_word(word))
}

/// A house number: up to four digits, then maybe a letter or a second
/// number, as in `12A`, `22-24` or `100/2`.
fn is_house_number(word: &str) -> bool {
    let digits = word.bytes().take_while(u8::is_ascii_digit).count();
    let rest = &word[digits..];
    (1..=4).contains(&digits)
        && rest.len() <= 4
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-'))
}

/// A street the Belgian and Dutch way: a name, then the number, then maybe
/// a box. French speakers also put the number first.
fn is_street(tokens: &[&str]) -> bool {
    let tokens = match tokens {
        [street @ .., word, _number] if words::is_box_word(word) => street,
        _ => tokens,
    };
    let is_name = |words: &[&str]| {
        !words.is_empty()
            && words.iter().all(|word| is_name_word(word))
            && words.iter().any(|word| word.chars().count() >= 3)
    };
    match tokens {
        [name @ .., number] if is_house_number(number) && is_name(name) => true,
        [number, name @ ..] => is_house_number(number) && is_name(name),
        [] => false,
    }
}

/// A street the American way: the number first, then at least two words.
fn is_american_street(tokens: &[&str]) -> bool {
    let Some((number, rest)) = tokens.split_first() else {
        return false;
    };
    let is_word = |word: &&str| {
        word.chars().any(char::is_alphabetic)
            && word
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '\'' | '#'))
    };
    let number_fits = number.starts_with(|c: char| c.is_ascii_digit())
        && number.len() <= 6
        && number.bytes().all(|byte| byte.is_ascii_alphanumeric());
    number_fits && rest.len() >= 2 && rest.iter().all(is_word)
}

/// A line of its own for a flat or office: `Apt 4B`, `Suite 100`, `#12`.
fn is_unit(line: &str) -> bool {
    match tokens(line).as_slice() {
        [word, number] => words::is_unit_word(word) && is_unit_number(number),
        [number] => number.strip_prefix('#').is_some_and(is_unit_number),
        _ => false,
    }
}

fn is_unit_number(word: &str) -> bool {
    !word.is_empty() && word.len() <= 6 && word.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// Up to two lines of a person or a company above the street.
fn are_names(lines: &[&str]) -> bool {
    lines.len() <= MAX_NAME_LINES
        && lines
            .iter()
            .all(|line| line.chars().any(char::is_alphabetic))
}
