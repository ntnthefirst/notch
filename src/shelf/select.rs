//! Which files on the shelf are selected, picked the way Explorer does it.
//!
//! A plain press selects one file. Ctrl adds or takes away one, Shift
//! selects everything from the anchor to the pressed file, and both
//! together add that stretch to what is selected already.
//!
//! Two things wait for the button to come up again, as in Explorer: a
//! plain press on one of several selected files, and a Ctrl press on a
//! selected file. Until then the selection stays whole, so that it can be
//! dragged away as it is.

use super::model::ItemId;

/// The keys held down during a press or a key stroke.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
}

impl Mods {
    pub const NONE: Self = Self {
        ctrl: false,
        shift: false,
    };
    pub const CTRL: Self = Self {
        ctrl: true,
        shift: false,
    };
    pub const SHIFT: Self = Self {
        ctrl: false,
        shift: true,
    };
    pub const CTRL_SHIFT: Self = Self {
        ctrl: true,
        shift: true,
    };
}

/// Where the keyboard moves the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// This many places further; negative is back. A grid passes its
    /// number of columns for the up and down keys.
    By(isize),
    First,
    Last,
}

/// What a press leaves to be done when the button comes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    /// Select only this file.
    Only(ItemId),
    /// Take this file out of the selection.
    Deselect(ItemId),
}

/// The selection. Every call takes the files in shelf order, as that is
/// what a stretch from one file to another runs along.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    chosen: Vec<ItemId>,
    /// Where a Shift stretch starts.
    anchor: Option<ItemId>,
    /// The file the keyboard is on, and the one Space previews.
    focus: Option<ItemId>,
    pending: Option<Pending>,
}

impl Selection {
    pub fn contains(&self, id: ItemId) -> bool {
        self.chosen.contains(&id)
    }

    pub fn len(&self) -> usize {
        self.chosen.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chosen.is_empty()
    }

    pub const fn focus(&self) -> Option<ItemId> {
        self.focus
    }

    /// The pointer went down on a file.
    pub fn press(&mut self, order: &[ItemId], id: ItemId, mods: Mods) {
        self.pending = None;
        if !order.contains(&id) {
            return;
        }
        match (mods.ctrl, mods.shift) {
            (false, false) => {
                if self.contains(id) {
                    self.pending = Some(Pending::Only(id));
                } else {
                    self.chosen = vec![id];
                }
                self.anchor = Some(id);
            }
            (true, false) => {
                if self.contains(id) {
                    self.pending = Some(Pending::Deselect(id));
                } else {
                    self.chosen.push(id);
                }
                self.anchor = Some(id);
            }
            (extend, true) => self.stretch_to(order, id, !extend),
        }
        self.focus = Some(id);
    }

    /// The button came up where it went down: the press was a click.
    pub fn release(&mut self) {
        match self.pending.take() {
            Some(Pending::Only(id)) => self.chosen = vec![id],
            Some(Pending::Deselect(id)) => self.chosen.retain(|chosen| *chosen != id),
            None => {}
        }
    }

    /// The press turned into a drag, so what it left for the release is
    /// off: the selection goes along as it is.
    pub fn drag_started(&mut self) {
        self.pending = None;
    }

    /// The pointer went down beside the files. With Ctrl or Shift held
    /// Explorer keeps the selection, as the user is likely still adding
    /// to it.
    pub fn press_beside(&mut self, mods: Mods) {
        self.pending = None;
        if !mods.ctrl && !mods.shift {
            self.chosen.clear();
        }
    }

    pub fn select_all(&mut self, order: &[ItemId]) {
        self.pending = None;
        self.chosen = order.to_vec();
        if self.focus.is_none() {
            self.focus = order.first().copied();
        }
        if self.anchor.is_none() {
            self.anchor = self.focus;
        }
    }

    /// Selects nothing. The focus stays, so the keyboard carries on from
    /// where it was.
    pub fn clear(&mut self) {
        self.pending = None;
        self.chosen.clear();
    }

    /// Selects exactly these files, for example the ones just dropped.
    pub fn set(&mut self, order: &[ItemId], ids: &[ItemId]) {
        self.pending = None;
        self.chosen = order
            .iter()
            .copied()
            .filter(|id| ids.contains(id))
            .collect();
        self.anchor = self.chosen.first().copied();
        self.focus = self.anchor;
    }

    /// Adds the focused file to the selection or takes it out, as
    /// Ctrl+Space does in Explorer.
    pub fn toggle_focused(&mut self) {
        self.pending = None;
        let Some(id) = self.focus else { return };
        if self.contains(id) {
            self.chosen.retain(|chosen| *chosen != id);
        } else {
            self.chosen.push(id);
        }
        self.anchor = Some(id);
    }

    /// Moves the focus with the keyboard. Plain, the selection follows
    /// it; with Shift it stretches from the anchor; with Ctrl only the
    /// focus moves.
    pub fn step(&mut self, order: &[ItemId], to: Move, mods: Mods) {
        self.pending = None;
        let Some(last) = order.len().checked_sub(1) else {
            return;
        };
        let from = self.focus.and_then(|id| position(order, id));
        let index = match (to, from) {
            (Move::First, _) => 0,
            (Move::Last, _) => last,
            // With no focus yet, the first key lands on an end.
            (Move::By(places), None) => {
                if places < 0 {
                    last
                } else {
                    0
                }
            }
            (Move::By(places), Some(from)) => from.saturating_add_signed(places).min(last),
        };
        let id = order[index];
        if mods.shift {
            self.stretch_to(order, id, !mods.ctrl);
        } else if !mods.ctrl {
            self.chosen = vec![id];
            self.anchor = Some(id);
        }
        self.focus = Some(id);
    }

    /// Forgets files that left the shelf. When the focused file is among
    /// them the focus moves to the file that took its place, or to the
    /// last one. `before` is the order as it was, `after` as it is now.
    pub fn retain(&mut self, before: &[ItemId], after: &[ItemId]) {
        self.pending = None;
        self.chosen.retain(|id| after.contains(id));
        if self.anchor.is_some_and(|id| !after.contains(&id)) {
            self.anchor = None;
        }
        let Some(focus) = self.focus else { return };
        if after.contains(&focus) {
            return;
        }
        // Count the survivors in front of the old place: that is the
        // index of whatever moved up into it.
        let place = position(before, focus).map_or(0, |index| {
            before[..index]
                .iter()
                .filter(|id| after.contains(id))
                .count()
        });
        self.focus = after.get(place).or(after.last()).copied();
    }

    /// The chosen files in shelf order.
    pub fn in_order<'a>(&'a self, order: &'a [ItemId]) -> impl Iterator<Item = ItemId> + 'a {
        order.iter().copied().filter(|id| self.contains(*id))
    }

    /// Selects everything from the anchor to `id`. `replace` drops what
    /// was selected outside that stretch; otherwise it is added.
    fn stretch_to(&mut self, order: &[ItemId], id: ItemId, replace: bool) {
        let anchor = self
            .anchor
            .filter(|anchor| order.contains(anchor))
            .or(self.focus.filter(|focus| order.contains(focus)))
            .or(order.first().copied());
        let ends = anchor
            .and_then(|anchor| position(order, anchor))
            .zip(position(order, id));
        let Some((from, to)) = ends else { return };
        self.anchor = anchor;
        if replace {
            self.chosen.clear();
        }
        for stretch in &order[from.min(to)..=from.max(to)] {
            if !self.chosen.contains(stretch) {
                self.chosen.push(*stretch);
            }
        }
    }
}

fn position(order: &[ItemId], id: ItemId) -> Option<usize> {
    order.iter().position(|other| *other == id)
}

#[cfg(test)]
mod tests;
