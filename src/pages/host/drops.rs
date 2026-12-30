//! Drags: from another program onto a page, and from a page out of the
//! panel. The window calls the first three for what its drop target
//! hears; the last follows a press that travels.

use super::super::context::Context;
use super::super::drops::{Hover, taker};
use super::super::effect::Effect;
use super::super::page::PageId;
use super::keyboard::By;
use super::{Face, Host, focus};
use crate::geometry::Point;
use crate::shelf::payload::{Feedback, Offer, Payload};
use crate::theme::kit::CLICK_SLOP;

impl Host {
    /// The page the panel opens on for a drag that brings it out, when
    /// there is one that takes it.
    pub fn page_for(&self, offer: &Offer) -> Option<PageId> {
        let page = taker(offer);
        self.book.index_of(page).is_some().then_some(page)
    }

    /// Something is dragged over the panel. The answer is what the pointer
    /// shows. The page that is open may take it; when it has no use for
    /// it, the panel goes to the page that has.
    pub fn drag_over(&mut self, offer: &Offer, at: Point, cx: &Context<'_>) -> Feedback {
        let over = Hover::Over { offer, at };
        let open = self.current();
        let answer = self.hover(open, over, cx);
        let better = self.page_for(offer).filter(|page| Some(*page) != open);
        let Some(better) = better.filter(|_| answer == Feedback::None) else {
            return answer;
        };
        self.hover(open, Hover::Gone, cx);
        if self.face == Face::Open {
            self.go(better, By::Pointer, cx);
        } else {
            self.open(Some(better));
        }
        self.hover(Some(better), over, cx)
    }

    /// The drag left the panel without a drop.
    pub fn drag_left(&mut self, cx: &Context<'_>) {
        let open = self.current();
        self.hover(open, Hover::Gone, cx);
    }

    /// Something was dropped on the panel. The answer is what the program
    /// it came from is told, beside what the app has to do.
    pub fn dropped(
        &mut self,
        payload: Payload,
        at: Point,
        cx: &Context<'_>,
    ) -> (Feedback, Vec<Effect>) {
        let mut effects = Vec::new();
        let Some(open) = self.current() else {
            return (Feedback::None, effects);
        };
        let answer = self.ask(open, cx, &mut effects, |page, reply| {
            page.dropped(payload, at, cx, reply)
        });
        self.hover(Some(open), Hover::Gone, cx);
        (answer, effects)
    }

    fn hover(&mut self, page: Option<PageId>, hover: Hover<'_>, cx: &Context<'_>) -> Feedback {
        let page = page.and_then(|page| self.book.page(page));
        page.map_or(Feedback::None, |page| page.hovered(hover, cx))
    }

    /// The pointer moved to `at`. A press that travels asks its page once
    /// whether the user takes something along; from then on it is no
    /// press any more. Returns whether it does.
    pub(super) fn lift(&mut self, at: Point, cx: &Context<'_>, effects: &mut Vec<Effect>) -> bool {
        let Some(from) = self.grip else {
            return false;
        };
        if (at.x - from.x).abs().max((at.y - from.y).abs()) < CLICK_SLOP {
            return false;
        }
        self.grip = None;
        let held = self.kit.interaction().pressed();
        let owner = held.and_then(|id| focus::owner(self.kit.frame(), id, self.book.on_screen()));
        let (Some(id), Some(owner)) = (held, owner) else {
            return false;
        };
        let lifted = self.ask(owner, cx, effects, |page, reply| page.lifted(id, cx, reply));
        if lifted {
            self.kit.interaction_mut().let_go();
        }
        lifted
    }
}
