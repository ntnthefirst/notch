//! What became different between two frames, as the events a screen
//! reader needs to keep up.

use std::collections::HashMap;
use std::fmt;

use super::{Key, Tree};
use crate::reveal::Target;
use crate::theme::accessibility::{SIBLING_CHANGES_MOST, STRUCTURE_CHANGES_MOST};

/// One thing a screen reader is told after a frame.
#[derive(Clone, PartialEq, Eq)]
pub enum Change {
    /// What is inside this node is no longer what it was: nodes came,
    /// went or changed places, or too many of them changed to say so one
    /// by one. `None` is the panel as a whole.
    Structure(Option<Key>),
    /// The node is called something else. `None` is the panel as a whole.
    Name(Option<Key>),
    /// The node holds something else: on or off, a number, a text.
    Value(Key),
    /// The node became the chosen one of its set.
    Selected(Key),
    /// The keyboard went to this node.
    Focus(Key),
    /// Words a page wants said out loud, such as "Gekopieerd".
    Announce(String),
}

impl fmt::Debug for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Structure(key) => f.debug_tuple("Structure").field(key).finish(),
            Self::Name(key) => f.debug_tuple("Name").field(key).finish(),
            Self::Value(key) => f.debug_tuple("Value").field(key).finish(),
            Self::Selected(key) => f.debug_tuple("Selected").field(key).finish(),
            Self::Focus(key) => f.debug_tuple("Focus").field(key).finish(),
            // What is announced can quote what was copied.
            Self::Announce(words) => write!(f, "Announce({} bytes)", words.len()),
        }
    }
}

/// What a screen reader has to be told when the panel went from `old` to
/// `new`, in the order to tell it: first what is there, then what it is
/// called and holds, then where the keyboard is.
///
/// The number of events does not grow with the panel. A node whose
/// children came, went or moved is one event, whatever happened below it.
/// When many children of one node change their name or value at once,
/// that is one event for the node too, and only what changed on the node
/// with the keyboard is still said. And when that happens in many places,
/// the whole panel is reported once.
pub fn changes(old: &Tree, new: &Tree) -> Vec<Change> {
    let mut out = Vec::new();
    if old.shown() != new.shown() {
        // Another panel altogether: nothing finer is worth saying.
        out.push(Change::Structure(None));
        if new.shown() != Target::Hidden {
            out.push(Change::Name(None));
        }
        out.extend(focus(old, new));
        return out;
    }
    let mut stale = restructured(old, new);
    let edits = edits(old, new);
    stale.extend(crowded(new, &edits));
    let stale = topmost(new, stale);
    out.extend(stale.iter().map(|&slot| {
        let key = slot.and_then(|at| new.get(at)).map(|node| node.key);
        Change::Structure(key)
    }));
    let told = |at: usize| new.focus() == Some(at) || !below(new, at, &stale);
    let edits = edits.into_iter().filter(|(at, _)| told(*at));
    out.extend(edits.map(|(_, change)| change));
    out.extend(focus(old, new));
    out
}

/// A place whose children are compared: a node, or `None` for the panel.
type Slot = Option<usize>;

/// The slots of `new` whose children are not the children they had in
/// `old`, in the same order.
fn restructured(old: &Tree, new: &Tree) -> Vec<Slot> {
    let keys = |tree: &Tree, children: &[usize]| -> Vec<Key> {
        children
            .iter()
            .filter_map(|&at| tree.get(at))
            .map(|node| node.key)
            .collect()
    };
    let mut stale = Vec::new();
    if keys(old, old.top()) != keys(new, new.top()) {
        stale.push(None);
    }
    for (at, node) in new.nodes().iter().enumerate() {
        // A node that is new itself is news of the node it is part of.
        let Some(before) = old.node(node.key) else {
            continue;
        };
        if keys(old, &before.children) != keys(new, &node.children) {
            stale.push(Some(at));
        }
    }
    stale
}

/// The nodes that are in both trees and are called, hold or are chosen
/// differently, by their place in `new`.
fn edits(old: &Tree, new: &Tree) -> Vec<(usize, Change)> {
    let mut edits = Vec::new();
    for (at, node) in new.nodes().iter().enumerate() {
        let Some(before) = old.node(node.key) else {
            continue;
        };
        if before.name != node.name {
            edits.push((at, Change::Name(Some(node.key))));
        }
        if before.held != node.held {
            edits.push((at, Change::Value(node.key)));
        }
        if node.selected && !before.selected {
            edits.push((at, Change::Selected(node.key)));
        }
    }
    edits
}

/// The slots in which more nodes changed than are worth an event each.
fn crowded(new: &Tree, edits: &[(usize, Change)]) -> Vec<Slot> {
    let mut counts: HashMap<Slot, usize> = HashMap::new();
    let mut last = None;
    for (at, _) in edits {
        // A node with several changes counts once.
        if last == Some(*at) {
            continue;
        }
        last = Some(*at);
        let slot = new.get(*at).and_then(|node| node.parent);
        *counts.entry(slot).or_insert(0) += 1;
    }
    let mut crowded: Vec<Slot> = counts
        .into_iter()
        .filter(|(_, count)| *count > SIBLING_CHANGES_MOST)
        .map(|(slot, _)| slot)
        .collect();
    crowded.sort_unstable();
    crowded
}

/// `stale` without the slots that lie inside another of its slots, and
/// as the panel alone when there are too many left. In drawing order.
fn topmost(new: &Tree, mut stale: Vec<Slot>) -> Vec<Slot> {
    stale.sort_unstable();
    stale.dedup();
    if stale.contains(&None) {
        return vec![None];
    }
    let kept: Vec<Slot> = stale
        .iter()
        .copied()
        .filter(|slot| slot.is_some_and(|at| !below(new, at, &stale)))
        .collect();
    if kept.len() > STRUCTURE_CHANGES_MOST {
        return vec![None];
    }
    kept
}

/// Whether the node at `at` lies inside one of `slots`.
fn below(new: &Tree, at: usize, slots: &[Slot]) -> bool {
    if slots.contains(&None) {
        return true;
    }
    let mut parent = new.get(at).and_then(|node| node.parent);
    while let Some(at) = parent {
        if slots.contains(&Some(at)) {
            return true;
        }
        parent = new.get(at).and_then(|node| node.parent);
    }
    false
}

/// The event for the keyboard having gone to another node.
fn focus(old: &Tree, new: &Tree) -> Option<Change> {
    let key = |tree: &Tree| tree.get(tree.focus()?).map(|node| node.key);
    let now = key(new)?;
    (key(old) != Some(now)).then_some(Change::Focus(now))
}

#[cfg(test)]
mod tests;
