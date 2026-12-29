//! Where something takes place: what follows `@`, and what follows `in`,
//! `bij` or `at` when it is written as a name, with a capital.
//!
//! `in Gent`, `bij Otomat`, `at Luigi's Pizza`, `in de Vooruit`,
//! `@ kantoor`. Not `in de keuken` or `at home`: without a capital those
//! words can be anything, and they stay in the title.

use std::ops::Range;

use super::tokens::{Kind, Line};
use super::words;

const SIGN: char = '@';
/// Marks inside a name, when they stand right against it: `Luigi's`,
/// `Sint-Pieters`, `St. Anna`.
const INSIDE: [char; 5] = ['\'', '\u{2019}', '-', '.', '/'];
/// A mark inside a name that stands on its own: `Bar & Grill`.
const JOINING: char = '&';

/// A place and the tokens that say so.
pub(super) struct Place {
    /// Everything that was understood: the word or sign and the name.
    pub whole: Range<usize>,
    /// The name alone.
    pub name: Range<usize>,
}

/// The first place among the tokens that nothing else has taken.
pub(super) fn find(line: &Line, taken: &[bool]) -> Option<Place> {
    (0..line.len()).find_map(|at| place_at(line, taken, at))
}

fn place_at(line: &Line, taken: &[bool], at: usize) -> Option<Place> {
    let free = |at: usize| taken.get(at) == Some(&false);
    let sign = line.is_mark(at, &[SIGN]);
    let word = line.is_word(at, words::PLACE) && line.starts_fresh(at);
    if !free(at) || !(sign || word) {
        return None;
    }
    let name = at + 1;
    // "in de Vooruit", "at the Hilton"
    let article = !sign && line.is_word(name, words::ARTICLES) && free(name);
    let first = name + usize::from(article);
    let opens = free(first)
        && match line.kind(first)? {
            Kind::Word => sign || is_name(line, first),
            Kind::Number(_) | Kind::LongNumber => sign,
            Kind::Mark(_) => false,
        };
    if !opens {
        return None;
    }
    let mut end = first + 1;
    while free(end) && goes_on(line, end, free(end + 1)) {
        end += 1;
    }
    // A mark at the end closes the sentence, not the name.
    while end > first + 1 && matches!(line.kind(end - 1), Some(Kind::Mark(_))) {
        end -= 1;
    }
    Some(Place {
        whole: at..end,
        name: name..end,
    })
}

/// Whether the word at a position is written as a name: with a capital,
/// and not a day or a month.
fn is_name(line: &Line, at: usize) -> bool {
    line.capital(at) && !line.word(at).is_some_and(words::is_date_word)
}

/// Whether the token at a position still belongs to the name before it.
fn goes_on(line: &Line, at: usize, more: bool) -> bool {
    match line.kind(at) {
        Some(Kind::Word) => {
            let small = line.is_word(at, words::NAME_PARTS) && more && is_name(line, at + 1);
            line.glued(at) || is_name(line, at) || small
        }
        Some(Kind::Number(_) | Kind::LongNumber) => true,
        Some(Kind::Mark(mark)) => mark == JOINING || (INSIDE.contains(&mark) && line.glued(at)),
        None => false,
    }
}
