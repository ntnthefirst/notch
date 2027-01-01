//! Where the keyboard goes next: the order of the Tab key, the siblings in
//! a list or a row of tabs, and the nearest control in a direction.

use super::Key;
use crate::geometry::Rect;
use crate::ui::{Element, Frame, Id};

/// How much more a step sideways counts than a step in the direction of
/// the arrow, when the nearest control is looked for. High enough that a
/// control straight ahead wins over a closer one off to the side.
const SIDEWAYS: f32 = 3.0;

/// Controls that overlap by less than this, in DIPs, still count as lying
/// next to each other: edges on half pixels must not hide a neighbour.
const TOUCHING: f32 = 0.5;

/// The list or row of tabs `element` is part of, when it is in one.
pub(super) fn roving_parent<'a>(frame: &'a Frame, element: &Element) -> Option<&'a Element> {
    element
        .parent
        .and_then(|parent| frame.get(parent))
        .filter(|parent| parent.role.is_roving())
}

/// Whether the Tab key stops at `element`. A list or a row of tabs is one
/// stop: its selected member, or its first when none is selected.
pub(crate) fn is_stop(frame: &Frame, element: &Element) -> bool {
    if !element.is_usable() || element.aside {
        return false;
    }
    let Some(parent) = roving_parent(frame, element) else {
        return true;
    };
    let members = || frame.children(parent.id).filter(|child| child.is_usable());
    let chosen = members()
        .find(|child| child.selected)
        .or_else(|| members().next());
    chosen.is_some_and(|chosen| chosen.id == element.id)
}

/// The stop the Tab key goes to from `current`, forward or back, around
/// the ends. From nowhere it goes to the first stop, or back to the last.
pub(super) fn next_stop(frame: &Frame, current: Option<Id>, forward: bool) -> Option<Id> {
    let elements = frame.elements();
    let here = current.and_then(|id| elements.iter().position(|element| element.id == id));
    let group = here
        .and_then(|index| roving_parent(frame, &elements[index]))
        .map(|parent| parent.id);
    // Leaving a list means leaving all of it, not going to its next row.
    let leaves = |element: &Element| group.is_none() || element.parent != group;
    let stop = |index: usize| {
        let element = &elements[index];
        (is_stop(frame, element) && leaves(element)).then_some(element.id)
    };
    let count = elements.len();
    let start = match (here, forward) {
        (Some(index), _) => index,
        // One before the first, or one past the last.
        (None, true) => count.checked_sub(1)?,
        (None, false) => 0,
    };
    (1..=count)
        .map(|offset| {
            if forward {
                (start + offset) % count
            } else {
                (start + count - offset % count) % count
            }
        })
        .find_map(stop)
        .or(current.filter(|_| here.is_some()))
}

/// The member of the same list or row of tabs that `key` leads to from
/// `element`: the next or the previous one, or the first or the last.
pub(super) fn sibling(frame: &Frame, element: &Element, key: Key) -> Option<Id> {
    let parent = element.parent?;
    let members = || frame.children(parent).filter(|child| child.is_usable());
    let at = members().position(|child| child.id == element.id)?;
    let target = match key {
        Key::Left | Key::Up => members().nth(at.checked_sub(1)?),
        Key::Right | Key::Down => members().nth(at + 1),
        Key::Home => members().next(),
        Key::End => members().last(),
        _ => None,
    }?;
    (target.id != element.id).then_some(target.id)
}

/// The usable element nearest to `from` in the direction of an arrow key.
pub(super) fn neighbour(frame: &Frame, from: &Element, key: Key) -> Option<Id> {
    frame
        .elements()
        .iter()
        .filter(|element| element.id != from.id && element.is_usable())
        .filter(|element| !element.visible.is_empty() && !element.aside)
        .filter_map(|element| Some((distance(&from.rect, &element.rect, key)?, element.id)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

/// The tile of the grid `grid` nearest to `from` in the direction of an
/// arrow key, whether it is in view or not. Sideways it stays in its row.
pub(super) fn next_tile(frame: &Frame, from: &Element, grid: Id, key: Key) -> Option<Id> {
    let sideways = matches!(key, Key::Left | Key::Right);
    let in_row =
        |to: &Rect| apart(from.rect.top(), from.rect.bottom(), to.top(), to.bottom()) <= 0.0;
    frame
        .children(grid)
        .filter(|element| element.id != from.id && element.is_usable())
        .filter(|element| !sideways || in_row(&element.rect))
        .filter_map(|element| Some((distance(&from.rect, &element.rect, key)?, element.id)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

/// How far `to` is from `from` when going the way of `key`, or `None` when
/// it does not lie that way: it has to start where `from` ends, so a wide
/// control underneath is below and not also to the right.
fn distance(from: &Rect, to: &Rect, key: Key) -> Option<f32> {
    let across = || apart(from.top(), from.bottom(), to.top(), to.bottom());
    let along = || apart(from.left(), from.right(), to.left(), to.right());
    let (ahead, gap) = match key {
        Key::Left => (from.left() - to.right(), across()),
        Key::Right => (to.left() - from.right(), across()),
        Key::Up => (from.top() - to.bottom(), along()),
        Key::Down => (to.top() - from.bottom(), along()),
        _ => return None,
    };
    (ahead > -TOUCHING).then_some(ahead.max(0.0) + SIDEWAYS * gap)
}

/// The free space between two stretches on a line; zero when they overlap.
fn apart(a_start: f32, a_end: f32, b_start: f32, b_end: f32) -> f32 {
    (b_start - a_end).max(a_start - b_end).max(0.0)
}
