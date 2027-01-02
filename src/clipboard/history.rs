//! The clipboard history: what was copied, newest first.
//!
//! It lives in memory and nowhere else. Pinned items stand on top in the
//! order they were pinned and never leave to make room; the rest follow,
//! newest first, and the oldest of them leave when a limit is reached.

use super::item::{Capture, Item, ItemId};
use super::privacy::Permit;
use super::search::{self, Query, Results};
use crate::theme::clipboard::{HISTORY_MAX_BYTES, HISTORY_MAX_ITEM_BYTES, HISTORY_MAX_ITEMS};

#[cfg(test)]
mod tests;

/// How much a history keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Items kept at most. Pinned items count, but only others leave.
    pub max_items: usize,
    /// Bytes all items together may take.
    pub max_bytes: usize,
    /// Bytes one item may take. Without this, one huge copy would push
    /// out everything else.
    pub max_item_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_items: HISTORY_MAX_ITEMS,
            max_bytes: HISTORY_MAX_BYTES,
            max_item_bytes: HISTORY_MAX_ITEM_BYTES,
        }
    }
}

/// Why a capture was not kept. Nothing of it stays behind: pixel data it
/// named is the caller's to free.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skipped {
    /// There was nothing to show or paste.
    Blank,
    /// It is larger than one item may be.
    TooLarge,
}

/// What adding a capture did.
#[derive(Debug, PartialEq, Eq)]
pub struct Added {
    pub id: ItemId,
    /// The content was there already and only moved to the front.
    pub known: bool,
    /// Items that left to make room. Whoever owns their pixel data can
    /// free it now.
    pub evicted: Vec<Item>,
}

#[derive(Debug, Default)]
pub struct History {
    /// Pinned items first, then the rest from newest to oldest.
    items: Vec<Item>,
    limits: Limits,
    next_id: u64,
}

impl History {
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            ..Self::default()
        }
    }

    /// Every item in the order the page shows them.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, id: ItemId) -> Option<&Item> {
        self.items.iter().find(|item| item.id() == id)
    }

    /// Bytes all items together count for.
    pub fn byte_size(&self) -> usize {
        self.items.iter().map(Item::byte_size).sum()
    }

    /// The items a query shows, best first. An empty query shows them all.
    pub fn search(&self, query: &Query<'_>) -> Results<'_> {
        search::search(&self.items, query)
    }

    /// Records a clipboard change. Taking the permit by value means a
    /// change that the privacy decision refused cannot get in here, and
    /// that one decision records one change.
    ///
    /// Content that is already there is not kept twice: its item takes
    /// the newer time, source and formatting and moves to the front. A
    /// pinned item stays where it is pinned.
    pub fn add(&mut self, _permit: Permit, capture: Capture) -> Result<Added, Skipped> {
        if capture.content.is_blank() {
            return Err(Skipped::Blank);
        }
        let largest = self.limits.max_item_bytes.min(self.limits.max_bytes);
        if capture.content.byte_size() > largest {
            return Err(Skipped::TooLarge);
        }
        let found = self
            .items
            .iter()
            .position(|item| item.content().same_as(&capture.content));
        let id = match found {
            Some(at) => {
                let mut item = self.items.remove(at);
                item.refresh(capture);
                let id = item.id();
                let to = if item.is_pinned() {
                    at
                } else {
                    self.pinned_count()
                };
                self.items.insert(to, item);
                id
            }
            None => {
                let id = ItemId(self.next_id);
                self.next_id += 1;
                self.items
                    .insert(self.pinned_count(), Item::new(id, capture));
                id
            }
        };
        Ok(Added {
            id,
            known: found.is_some(),
            evicted: self.make_room(id),
        })
    }

    /// Pins an item or lets it go. A new pin joins the pinned items as
    /// their last; an item that lost its pin becomes the first of the
    /// rest, so it stays in sight. Says whether the item exists.
    pub fn set_pinned(&mut self, id: ItemId, pinned: bool) -> bool {
        let Some(at) = self.position(id) else {
            return false;
        };
        let mut item = self.items.remove(at);
        if item.is_pinned() == pinned {
            self.items.insert(at, item);
            return true;
        }
        item.set_pinned(pinned);
        // Without the item, the count is the border between the groups:
        // the end of the pinned and the start of the rest.
        self.items.insert(self.pinned_count(), item);
        true
    }

    /// Removes one item, pinned or not.
    pub fn delete(&mut self, id: ItemId) -> Option<Item> {
        let at = self.position(id)?;
        Some(self.items.remove(at))
    }

    /// Removes every item that is not pinned, and hands them back so that
    /// their pixel data can be freed.
    pub fn clear(&mut self) -> Vec<Item> {
        let border = self.pinned_count();
        self.items.split_off(border)
    }

    /// Removes every item, the pinned ones too, and hands them back.
    pub fn forget_all(&mut self) -> Vec<Item> {
        std::mem::take(&mut self.items)
    }

    fn position(&self, id: ItemId) -> Option<usize> {
        self.items.iter().position(|item| item.id() == id)
    }

    fn pinned_count(&self) -> usize {
        self.items
            .iter()
            .take_while(|item| item.is_pinned())
            .count()
    }

    /// Lets the oldest items go until the limits hold. Pinned items stay,
    /// and so does `keep`, the item that just arrived: a copy that pushed
    /// itself out would be a copy that did nothing.
    fn make_room(&mut self, keep: ItemId) -> Vec<Item> {
        let mut evicted = Vec::new();
        let mut bytes = self.byte_size();
        while self.items.len() > self.limits.max_items || bytes > self.limits.max_bytes {
            let oldest = self
                .items
                .iter()
                .rposition(|item| !item.is_pinned() && item.id() != keep);
            let Some(at) = oldest else {
                break;
            };
            let item = self.items.remove(at);
            bytes -= item.byte_size();
            evicted.push(item);
        }
        evicted
    }
}
