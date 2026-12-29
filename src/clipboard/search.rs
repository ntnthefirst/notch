//! Type-to-search over the history.
//!
//! Every word typed must occur in an item. Case and diacritics do not
//! count. An item whose text starts with what was typed comes before one
//! where it starts a word, and that before one where it sits inside a
//! word; with several words, the weakest decides. Within one such group
//! the order of the history stands: pinned first, then newest.

pub(crate) mod fold;

#[cfg(test)]
mod tests;

use std::fmt;
use std::ops::Range;

use super::item::{Item, Kind};
use crate::theme::clipboard::{DIRECT_PASTE_SLOTS, SEARCH_WINDOW_BYTES};

/// The kinds a search lets through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindSet(u16);

impl KindSet {
    pub const NONE: Self = Self(0);
    pub const ALL: Self = Self((1 << Kind::ALL.len()) - 1);

    pub const fn only(kind: Kind) -> Self {
        Self::NONE.with(kind)
    }

    pub const fn with(self, kind: Kind) -> Self {
        Self(self.0 | Self::bit(kind))
    }

    pub const fn contains(self, kind: Kind) -> bool {
        self.0 & Self::bit(kind) != 0
    }

    const fn bit(kind: Kind) -> u16 {
        1 << kind as u16
    }
}

impl Default for KindSet {
    fn default() -> Self {
        Self::ALL
    }
}

/// What the user typed and which kinds they want to see.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Query<'a> {
    pub text: &'a str,
    pub kinds: KindSet,
}

impl fmt::Debug for Query<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // What was typed is as private as what was copied.
        write!(f, "Query({} bytes, {:?})", self.text.len(), self.kinds)
    }
}

/// Where a typed word was found; the best comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Rank {
    Prefix,
    WordStart,
    Inside,
}

/// One item a search shows.
#[derive(Debug, PartialEq, Eq)]
pub struct Hit<'a> {
    pub item: &'a Item,
    /// The parts of [`Item::label`] to highlight, as byte ranges in
    /// rising order that do not touch.
    pub ranges: Vec<Range<usize>>,
}

/// The items a search shows, in the order the page lists them.
#[derive(Debug, PartialEq, Eq)]
pub struct Results<'a> {
    hits: Vec<Hit<'a>>,
}

impl<'a> Results<'a> {
    pub fn hits(&self) -> &[Hit<'a>] {
        &self.hits
    }

    pub fn len(&self) -> usize {
        self.hits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }

    /// The item that Enter pastes.
    pub fn first(&self) -> Option<&'a Item> {
        self.hits.first().map(|hit| hit.item)
    }

    /// The item that a digit key pastes: 1 for the first one shown, up to
    /// 9. Any other number names nothing.
    pub fn slot(&self, number: usize) -> Option<&'a Item> {
        let index = number.checked_sub(1)?;
        (index < DIRECT_PASTE_SLOTS)
            .then(|| self.hits.get(index))
            .flatten()
            .map(|hit| hit.item)
    }
}

/// Searches items that stand in the order of the history.
///
/// Only the start of a long item is looked through, so that one keystroke
/// never costs more than a few thousand short items do.
pub fn search<'a>(items: &'a [Item], query: &Query<'_>) -> Results<'a> {
    let mut typed = String::new();
    fold::fold_into(query.text, &mut typed);
    let terms: Vec<&str> = typed.split_whitespace().collect();
    let mut folded = String::new();
    let mut ranked = Vec::new();
    for item in items
        .iter()
        .filter(|item| query.kinds.contains(item.kind()))
    {
        if terms.is_empty() {
            let ranges = Vec::new();
            ranked.push((Rank::Prefix, Hit { item, ranges }));
            continue;
        }
        let label = item.label();
        let window = super::head(&label, SEARCH_WINDOW_BYTES);
        folded.clear();
        fold::fold_into(window, &mut folded);
        if let Some((rank, found)) = find_all(&folded, &terms) {
            let ranges = fold::origins(window, found);
            ranked.push((rank, Hit { item, ranges }));
        }
    }
    // A stable sort: within one rank the order of the history stands.
    ranked.sort_by_key(|&(rank, _)| rank);
    Results {
        hits: ranked.into_iter().map(|(_, hit)| hit).collect(),
    }
}

/// Finds every term, or nothing. The rank is that of the weakest term.
pub(crate) fn find_all(text: &str, terms: &[&str]) -> Option<(Rank, Vec<Range<usize>>)> {
    let mut weakest = Rank::Prefix;
    let mut found = Vec::with_capacity(terms.len());
    for term in terms {
        let (rank, at) = find_best(text, term)?;
        weakest = weakest.max(rank);
        found.push(at..at + term.len());
    }
    Some((weakest, found))
}

/// The best place a term occurs: the first that starts a word, or else
/// the first of all.
fn find_best(text: &str, term: &str) -> Option<(Rank, usize)> {
    let mut inside = None;
    for (at, _) in text.match_indices(term) {
        match rank_at(text, at) {
            Rank::Inside => {
                inside.get_or_insert(at);
            }
            rank => return Some((rank, at)),
        }
    }
    inside.map(|at| (Rank::Inside, at))
}

fn rank_at(text: &str, at: usize) -> Rank {
    let before = &text[..at];
    match before.chars().next_back() {
        None => Rank::Prefix,
        Some(c) if c.is_alphanumeric() => Rank::Inside,
        // Leading space does not make a text start later.
        Some(_) if before.trim_start().is_empty() => Rank::Prefix,
        Some(_) => Rank::WordStart,
    }
}
