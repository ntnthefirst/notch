//! A view on content that is longer than there is room for.

use super::context::Shown;
use super::{Id, Role, Scroll, Ui, Value};
use crate::geometry::Rect;
use crate::render::{Fade, Result};
use crate::theme::kit::{SCROLL_BAR, SCROLL_BAR_INSET, SCROLL_BAR_MIN, SCROLL_FADE};

impl Ui<'_> {
    /// Shows content of `length` DIPs through `rect`, scrolled as
    /// `scroll` says. `inside` draws the content in the rectangle it is
    /// given, which lies where the content is now: partly outside the
    /// view. An edge that hides more content fades out.
    pub fn scroll_area<T>(
        &mut self,
        id: Id,
        rect: Rect,
        name: &str,
        scroll: &mut Scroll,
        length: f32,
        inside: impl FnOnce(&mut Self, Rect) -> Result<T>,
    ) -> Result<T> {
        let rect = self.snap_rect(rect);
        let (now, pace) = (self.env.now, self.env.pace);
        scroll.set_extent(length, rect.height(), now, pace);
        scroll.settle(now, pace);
        let moving = !scroll.is_settled(now);
        match scroll.wake_at() {
            // Fingers resting on the touchpad: nothing moves until they do.
            Some(time) => self.wake_at(time),
            None if moving => self.animate(),
            None => {}
        }
        let limit = scroll.limit();
        let offset = self.snap(scroll.offset(now));
        self.frame
            .add(id, Role::ScrollArea, rect)
            .name(name)
            .value(Value::Range {
                now: offset.clamp(0.0, limit),
                min: 0.0,
                max: limit,
                step: 0.0,
            });
        let fade = Fade::Vertical(
            offset.clamp(0.0, SCROLL_FADE),
            (limit - offset).clamp(0.0, SCROLL_FADE),
        );
        let content = Rect::new(
            rect.left(),
            rect.top() - offset,
            rect.width(),
            length.max(rect.height()),
        );
        self.frame.open(id);
        self.frame.clip(rect);
        let painter = self.painter;
        let drawn = painter.fade(rect, fade, || inside(self, content));
        self.frame.unclip();
        self.frame.close();
        self.scroll_bar(id, rect, offset, limit, moving);
        drawn
    }

    /// The thin bar that shows, while the content moves, which part of it
    /// is in view.
    fn scroll_bar(&mut self, id: Id, view: Rect, offset: f32, limit: f32, moving: bool) {
        let levels = self.look(
            id,
            Shown {
                on: moving,
                ..Shown::default()
            },
        );
        let shown = levels.on.clamp(0.0, 1.0);
        if limit <= 0.0 || shown <= 0.0 {
            return;
        }
        let bar = bar(view, offset, limit);
        let color = self.env.palette.text_tertiary.faded(shown);
        self.painter.fill_rounded(bar, bar.width() / 2.0, color);
    }
}

/// Where the bar is for a view that shows content scrolled `offset` of at
/// most `limit`. Its length is the share of the content that is in view.
fn bar(view: Rect, offset: f32, limit: f32) -> Rect {
    let room = (view.height() - 2.0 * SCROLL_BAR_INSET).max(0.0);
    let share = view.height() / (view.height() + limit);
    let length = (room * share).max(SCROLL_BAR_MIN).min(room);
    let along = (offset / limit).clamp(0.0, 1.0);
    Rect::new(
        view.right() - SCROLL_BAR_INSET - SCROLL_BAR,
        view.top() + SCROLL_BAR_INSET + (room - length) * along,
        SCROLL_BAR,
        length,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect::new(0.0, 100.0, 200.0, 204.0);

    #[test]
    fn the_bar_is_as_long_as_the_share_in_view_and_travels_the_rest() {
        // As much again is hidden: the bar is half the room.
        let top = bar(VIEW, 0.0, 204.0);
        assert_eq!(top, Rect::new(195.0, 102.0, 3.0, 100.0));
        let bottom = bar(VIEW, 204.0, 204.0);
        assert_eq!(bottom.bottom(), 302.0);
        assert_eq!(bar(VIEW, 102.0, 204.0).top(), 152.0);
    }

    #[test]
    fn the_bar_never_gets_too_short_to_see_and_stays_in_the_view() {
        let long = bar(VIEW, 0.0, 100_000.0);
        assert_eq!(long.height(), SCROLL_BAR_MIN);
        // Pulled past an end, it waits at that end.
        assert_eq!(bar(VIEW, -40.0, 204.0), bar(VIEW, 0.0, 204.0));
        assert_eq!(bar(VIEW, 900.0, 204.0), bar(VIEW, 204.0, 204.0));
    }
}
