//! Whom the wheel belongs to while it turns. Two fingers on a touchpad
//! send dozens of small steps for one movement, and go on sending while
//! the movement coasts out. All of them belong to the page or all of
//! them to the strip, so a list that reaches its end never turns the
//! page, and the tail of a page turn never scrolls the page that came.

use crate::theme::media::SWIPE_WHEEL_GAP_MS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    /// The page that is open.
    Page,
    /// The strip of pages.
    Strip,
}

/// One movement of the wheel, from its first step to its last.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Swipe {
    /// Whose it is, and the moment of its latest step in milliseconds.
    held: Option<(Owner, u64)>,
}

impl Swipe {
    /// Whose the movement is that a step at `now_ms` belongs to, when it
    /// is one that was going on already.
    pub(super) fn owner(&self, now_ms: u64) -> Option<Owner> {
        let (owner, last) = self.held?;
        (now_ms.saturating_sub(last) <= SWIPE_WHEEL_GAP_MS).then_some(owner)
    }

    /// The step at `now_ms` went to `owner`, and so does what follows.
    pub(super) fn hold(&mut self, owner: Owner, now_ms: u64) {
        self.held = Some((owner, now_ms));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_movement_keeps_its_owner_until_it_has_been_still_for_a_moment() {
        let mut swipe = Swipe::default();
        assert_eq!(swipe.owner(0), None);
        swipe.hold(Owner::Page, 1_000);
        assert_eq!(swipe.owner(1_000 + SWIPE_WHEEL_GAP_MS), Some(Owner::Page));
        swipe.hold(Owner::Page, 1_200);
        assert_eq!(swipe.owner(1_200 + SWIPE_WHEEL_GAP_MS), Some(Owner::Page));
        assert_eq!(swipe.owner(1_201 + SWIPE_WHEEL_GAP_MS), None);
    }
}
