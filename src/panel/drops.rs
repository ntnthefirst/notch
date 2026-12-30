//! Files and text that other programs bring to the panel.
//!
//! The panel itself only needs to know that something is dragged over it,
//! and where: that is what brings it out. What a drop means is up to
//! whoever takes it, and so is what happens to files that arrive without
//! a drag.

use std::rc::Weak;

use super::handler::Core;
use crate::geometry::Point;
use crate::platform::dragdrop::{DropEvent, DropHandler, ScreenPoint};
use crate::platform::px::PxPoint;
use crate::platform::window::WindowId;
use crate::shelf::payload::{Feedback, Offer, Payload};
use crate::shelf::targets::Action;

/// Takes what other programs bring to the panel. Points are in DIPs from
/// the corner of its window.
pub trait Drops {
    /// Something hovers over the panel. The answer is what the pointer
    /// shows; after "nothing" a release of the button is no drop.
    fn hover(&self, offer: &Offer, at: Point) -> Feedback;
    /// It went away without being dropped.
    fn left(&self);
    /// It was dropped. The answer is what the program it came from is told
    /// was done with it.
    fn dropped(&self, payload: Payload, at: Point) -> Feedback;
    /// Whether files that arrive without a drag have somewhere to go.
    /// This is asked before they are taken in, so that whoever brings
    /// them hears a no at once instead of losing them.
    fn takes_files(&self) -> bool;
    /// Files arrived without a drag, from the menu of Explorer or from a
    /// command line, with what to do with them already chosen: the same as
    /// a drop of them on that target.
    fn handed(&self, action: Action);
}

/// What Windows calls during a drag over the window. It holds the panel
/// loosely: Windows keeps it for as long as the window takes drops.
pub(super) fn handler(core: Weak<Core>, window: WindowId) -> DropHandler {
    Box::new(move |event| {
        core.upgrade()
            .map_or(Feedback::None, |core| core.dragged(window, event))
    })
}

impl Core {
    /// One step of a drag over the window.
    pub(super) fn dragged(&self, window: WindowId, event: DropEvent) -> Feedback {
        match event {
            DropEvent::Enter { offer, at } => {
                self.offer.replace(Some(offer));
                self.hover(window, at)
            }
            DropEvent::Over { at } => self.hover(window, at),
            DropEvent::Leave => {
                self.offer.take();
                self.drive(window, |controller, now, desk| {
                    controller.drag_ended(now, desk)
                });
                if let Some(taker) = self.taker() {
                    taker.left();
                }
                Feedback::None
            }
            DropEvent::Drop { payload, at } => {
                self.offer.take();
                // Before the panel reacts to the end of the drag, which
                // may move what the point is measured from.
                let spot = self.spot(at);
                self.drive(window, |controller, now, desk| {
                    controller.drag_ended(now, desk)
                });
                match (self.taker(), spot) {
                    (Some(taker), Some(spot)) => taker.dropped(payload, spot),
                    _ => Feedback::None,
                }
            }
        }
    }

    fn hover(&self, window: WindowId, at: ScreenPoint) -> Feedback {
        let pixel = PxPoint::new(at.x, at.y);
        self.drive(window, |controller, now, desk| {
            controller.drag_over(now, desk, pixel)
        });
        let Ok(offer) = self.offer.try_borrow() else {
            return Feedback::None;
        };
        match (self.taker(), offer.as_ref(), self.spot(at)) {
            (Some(taker), Some(offer), Some(spot)) => taker.hover(offer, spot),
            _ => Feedback::None,
        }
    }

    fn taker(&self) -> Option<std::rc::Rc<dyn Drops>> {
        self.taker.try_borrow().ok()?.clone()
    }

    /// A pixel of the desktop as a point of the window.
    fn spot(&self, at: ScreenPoint) -> Option<Point> {
        let placement = self.controller.try_borrow().ok()?.placement()?;
        Some(placement.to_stage(placement.to_window(PxPoint::new(at.x, at.y))))
    }
}
