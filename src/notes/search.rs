//! Finding notes by what was typed in the search field.
//!
//! Words are matched by the code that matches them on the clipboard page,
//! so both pages find things the same way: the words in any order,
//! without regard for capitals or accents, and better at the start of the
//! text or of a word than inside one.
//!
//! On top of that come the rules of this page. Pinned notes stay on top,
//! a note found by its title comes before one found by the rest of its
//! text, and notes that match equally well keep the order of the list.

#[cfg(test)]
mod tests;

use std::ops::Range;

use super::model::Note;
use crate::clipboard::search::{Found, Needle, Rank};
use crate::edit::cluster;
use crate::theme::notes::SEARCH_WINDOW_BYTES;

/// A note that was found.
#[derive(Debug)]
pub struct Hit<'a> {
    pub note: &'a Note,
    /// The parts of [`Note::text`] to highlight, in rising order. Empty
    /// when nothing was typed.
    pub ranges: Vec<Range<usize>>,
    /// Whether every word was found in the title. The ranges then lie in
    /// [`Note::title_range`], so a row that shows only the title can
    /// highlight them all.
    pub in_title: bool,
}

/// The notes that hold every word of `query`, the best first. Hand the
/// notes in as the page lists them, see [`super::model::Notes::ordered`]:
/// that order decides between notes that match equally well. A query
/// without words finds every note.
pub fn search<'a>(notes: impl IntoIterator<Item = &'a Note>, query: &str) -> Vec<Hit<'a>> {
    let needle = Needle::new(query);
    let mut scratch = String::new();
    let mut found: Vec<(Rank, Hit<'a>)> = notes
        .into_iter()
        .filter_map(|note| find(note, &needle, &mut scratch))
        .collect();
    // This sort leaves equal notes in the order they came in.
    found.sort_by_key(|(rank, hit)| (!hit.note.is_pinned(), !hit.in_title, *rank));
    found.into_iter().map(|(_, hit)| hit).collect()
}

fn find<'a>(note: &'a Note, needle: &Needle, scratch: &mut String) -> Option<(Rank, Hit<'a>)> {
    let hit = |ranges, in_title| Hit {
        note,
        ranges,
        in_title,
    };
    if needle.is_empty() {
        return Some((Rank::Prefix, hit(Vec::new(), true)));
    }
    let text = note.text();
    let title = note.title_range();
    if let Some(Found { rank, ranges }) = needle.find(&text[title.clone()], scratch) {
        let ranges = ranges
            .into_iter()
            .map(|range| title.start + range.start..title.start + range.end)
            .collect();
        return Some((rank, hit(ranges, true)));
    }
    // A note is found by how it starts. Looking through all of a very
    // long one would make every key in the search field slow.
    let window = &text[..cluster::floor(text, SEARCH_WINDOW_BYTES)];
    let Found { rank, ranges } = needle.find(window, scratch)?;
    Some((rank, hit(ranges, false)))
}
