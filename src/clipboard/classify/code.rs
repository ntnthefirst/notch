//! Tells source code from prose.
//!
//! No language is parsed. Every line collects points for marks that code
//! has and prose lacks: a brace at the end, a declaration, a call, an
//! operator. A single line needs several of them. A longer text needs
//! enough lines that each collect a few, and more of those than plain
//! sentences. Lists, headings and loose punctuation alone never get there.

mod line;
mod words;

#[cfg(test)]
mod tests;

use crate::theme::clipboard::{CODE_SCAN_BYTES, CODE_SCAN_LINES};

/// Points a single line needs to be code by itself.
const SINGLE_LINE_POINTS: u32 = 3;
/// Points that make one line of a longer text count as code.
const CODE_LINE_POINTS: u32 = 2;
/// Lines of code a longer text needs at least.
const MIN_CODE_LINES: usize = 2;
/// Share of the lines that must be code, in percent.
const CODE_SHARE: usize = 40;
/// Words a line needs before it can count as a sentence.
const SENTENCE_WORDS: usize = 4;
/// Share of those words that must be plain words, in percent.
const SENTENCE_SHARE: usize = 75;

/// Whether a text is source code rather than something written for people.
pub fn is_code(text: &str) -> bool {
    let text = crate::clipboard::head(text, CODE_SCAN_BYTES);
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .take(CODE_SCAN_LINES)
        .collect();
    match lines.as_slice() {
        [] => false,
        [only] => line::points(only, false) >= SINGLE_LINE_POINTS,
        lines => is_code_block(lines),
    }
}

fn is_code_block(lines: &[&str]) -> bool {
    let mut code = 0;
    let mut prose = 0;
    let mut counted = 0;
    for line in lines {
        let points = line::points(line, true);
        let trimmed = line.trim();
        if points >= CODE_LINE_POINTS {
            code += 1;
        } else if trimmed.starts_with('#') {
            // A comment in a script or a heading in a note: it says
            // nothing either way.
            continue;
        } else if points == 0 && is_sentence(trimmed) {
            prose += 1;
        }
        counted += 1;
    }
    code >= MIN_CODE_LINES && code * 100 >= counted * CODE_SHARE && code > prose
}

/// A line of mostly plain words.
fn is_sentence(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    let plain = words.iter().filter(|word| is_plain_word(word)).count();
    words.len() >= SENTENCE_WORDS && plain * 100 >= words.len() * SENTENCE_SHARE
}

/// Letters, with the punctuation that sentences put around and inside
/// words.
fn is_plain_word(word: &str) -> bool {
    let core = word.trim_matches(|c: char| {
        matches!(
            c,
            '.' | ',' | '!' | '?' | ':' | ';' | '"' | '\'' | '(' | ')' | '\u{2018}'..='\u{201d}'
        )
    });
    !core.is_empty()
        && core
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, '-' | '\'' | '\u{2019}'))
}
