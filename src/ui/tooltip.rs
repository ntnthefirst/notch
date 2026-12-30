//! The tooltip: a few words about the element the pointer rests on.

use super::{Id, Role, Ui};
use crate::geometry::{Point, Rect, Size};
use crate::motion::Animated;
use crate::render::Result;
use crate::render::text::Fit;
use crate::theme::kit::{
    RADIUS_SMALL, SPACE_TIGHT, TOOLTIP_GAP, TOOLTIP_LINES, TOOLTIP_MAX_WIDTH, TOOLTIP_PAD_X,
    TOOLTIP_PAD_Y, TOOLTIP_RISE,
};
use crate::theme::motion::{SETTLE_FRACTION, TOOLTIP};
use crate::theme::typography::CAPTION;

/// Which tooltip shows, and how far it has appeared.
pub(super) struct Tip {
    of: Option<Id>,
    shown: Animated,
}

impl Default for Tip {
    fn default() -> Self {
        Self {
            of: None,
            shown: Animated::new(0.0).with_precision(SETTLE_FRACTION),
        }
    }
}

impl Tip {
    /// Draws the tooltip that is due in this frame, on top of the page.
    pub(super) fn paint(&mut self, ui: &mut Ui<'_>) -> Result<()> {
        let (now, pace) = (ui.env.now, ui.env.pace);
        let due = ui.input.tooltip(ui.frame, now);
        if due != self.of {
            self.of = due;
            self.shown.set(0.0);
            if due.is_some() {
                self.shown.retarget(now, 1.0, TOOLTIP, pace);
            }
        }
        let Some(element) = self.of.and_then(|id| ui.frame.get(id)).copied() else {
            return Ok(());
        };
        let shown = self.shown.sample(now).value.clamp(0.0, 1.0);
        if !self.shown.is_settled(now) {
            ui.animate();
        }
        let fit = Fit::lines(TOOLTIP_MAX_WIDTH - 2.0 * TOOLTIP_PAD_X, TOOLTIP_LINES);
        let words = ui.text.layout(ui.frame.detail(&element), CAPTION, fit)?;
        let size = Size::new(
            words.size().width.ceil() + 2.0 * TOOLTIP_PAD_X,
            words.size().height + 2.0 * TOOLTIP_PAD_Y,
        );
        let (rect, below) = place(size, element.visible, ui.bounds);
        ui.frame
            .add(element.id.child("tooltip"), Role::Tooltip, rect)
            .name(words.text());
        // It arrives from the side of what it explains.
        let rise = (1.0 - shown) * TOOLTIP_RISE * if below { -1.0 } else { 1.0 };
        let rect = ui.snap_rect(rect.moved(0.0, rise));
        let palette = ui.env.palette;
        let painter = ui.painter;
        painter.translucent(rect, shown, || {
            ui.surface(rect, RADIUS_SMALL, palette.raised, palette.raised_rim);
            let origin = Point::new(rect.left() + TOOLTIP_PAD_X, rect.top() + TOOLTIP_PAD_Y);
            painter.text(&words, origin, palette.text);
            Ok(())
        })
    }
}

/// Where a tooltip of `size` goes for an element at `anchor`: centred
/// above it, below it when there is no room above, and moved sideways as
/// far as it takes to stay inside `bounds`. Also says whether it is below.
fn place(size: Size, anchor: Rect, bounds: Rect) -> (Rect, bool) {
    let above = anchor.top() - TOOLTIP_GAP - size.height;
    let below = above < bounds.top() + SPACE_TIGHT;
    let top = if below {
        anchor.bottom() + TOOLTIP_GAP
    } else {
        above
    };
    let furthest = (bounds.right() - SPACE_TIGHT - size.width).max(bounds.left() + SPACE_TIGHT);
    let left = (anchor.center().x - size.width / 2.0).clamp(bounds.left() + SPACE_TIGHT, furthest);
    (Rect::new(left, top, size.width, size.height), below)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Rect = Rect::new(0.0, 0.0, 400.0, 200.0);
    const SIZE: Size = Size::new(100.0, 24.0);

    #[test]
    fn a_tooltip_stands_centred_above_what_it_explains() {
        let anchor = Rect::new(180.0, 100.0, 40.0, 28.0);
        let (rect, below) = place(SIZE, anchor, BOUNDS);
        assert_eq!(rect, Rect::new(150.0, 70.0, 100.0, 24.0));
        assert!(!below);
    }

    #[test]
    fn without_room_above_it_goes_below() {
        let anchor = Rect::new(180.0, 8.0, 40.0, 28.0);
        let (rect, below) = place(SIZE, anchor, BOUNDS);
        assert_eq!(rect.top(), 42.0);
        assert!(below);
    }

    #[test]
    fn at_the_sides_it_stays_inside() {
        let left = Rect::new(0.0, 100.0, 28.0, 28.0);
        assert_eq!(place(SIZE, left, BOUNDS).0.left(), SPACE_TIGHT);
        let right = Rect::new(372.0, 100.0, 28.0, 28.0);
        assert_eq!(place(SIZE, right, BOUNDS).0.right(), 400.0 - SPACE_TIGHT);
        // Wider than there is room: it starts at the left edge.
        let wide = Size::new(900.0, 24.0);
        assert_eq!(place(wide, right, BOUNDS).0.left(), SPACE_TIGHT);
    }
}
