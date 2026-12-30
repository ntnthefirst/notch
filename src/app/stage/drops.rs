//! What other programs bring: files and text that are dragged to the
//! panel, and files from the menu of Explorer.

use super::Stage;
use crate::geometry::Point;
use crate::pages::Effect;
use crate::panel::Drops;
use crate::shelf::payload::{Feedback, Offer, Payload};
use crate::shelf::targets::Action;

impl Drops for Stage {
    fn hover(&self, offer: &Offer, at: Point) -> Feedback {
        let hovered = self.enter(|set, with| {
            let page = with.host.page_for(offer);
            if !page.is_some_and(|page| set.takes_drops(page)) {
                return Feedback::None;
            }
            with.redraw();
            with.lend(set, |host, cx| host.drag_over(offer, at, cx))
        });
        hovered.unwrap_or(Feedback::None)
    }

    fn left(&self) {
        self.enter(|set, with| {
            with.redraw();
            with.lend(set, |host, cx| host.drag_left(cx));
        });
    }

    fn dropped(&self, payload: Payload, at: Point) -> Feedback {
        let dropped = self.enter(|set, with| {
            let (answer, effects) = with.lend(set, |host, cx| host.dropped(payload, at, cx));
            with.redraw();
            for effect in effects {
                set.carry_out(effect, with);
            }
            answer
        });
        dropped.unwrap_or(Feedback::None)
    }

    fn takes_files(&self) -> bool {
        let inner = self.inner.try_borrow();
        inner.is_ok_and(|inner| inner.set.tray.takes_files())
    }

    fn handed(&self, action: Action) {
        self.enter(|set, with| set.carry_out(Effect::Take(action), with));
    }
}
