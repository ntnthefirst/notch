//! A button that gives permission to something: a whole answer to pick,
//! on as many lines as it takes. All of them look alike, none is the
//! main one, and no key presses one the user did not move to.

use super::button::press_scale;
use super::context::{Shown, pressable};
use super::{Id, Role, Ui};
use crate::geometry::{Point, Rect};
use crate::render::Result;
use crate::render::text::Fit;
use crate::theme::kit::{CHIP_PAD, CONTROL, DISABLED_FILL, RADIUS_ROW, SPACE_TIGHT};
use crate::theme::typography::BODY;

/// The most lines an answer runs to. The longest answer there can be
/// takes fewer, at the narrowest and the largest it is drawn.
const LINES: u32 = 8;

impl Ui<'_> {
    /// How high a choice of `width` is that shows `label` in full.
    pub fn choice_height(&self, label: &str, width: f32) -> Result<f32> {
        let layout = self.choice_words(label, width)?;
        Ok((layout.size().height.ceil() + 2.0 * SPACE_TIGHT).max(CONTROL))
    }

    fn choice_words(&self, label: &str, width: f32) -> Result<crate::render::text::Layout> {
        let room = (width - 2.0 * CHIP_PAD).max(1.0);
        let fit = Fit::lines(room, LINES).centered();
        self.text.layout(label, BODY, fit)
    }

    /// Draws one choice in `rect`, the `index`th of `count`. While it is
    /// `disabled` it takes no pointer and no key.
    pub fn choice(
        &mut self,
        id: Id,
        rect: Rect,
        label: &str,
        (index, count): (usize, usize),
        disabled: bool,
    ) -> Result<()> {
        let rect = self.snap_rect(rect);
        self.frame
            .add(id, Role::Button, rect)
            .name(label)
            .position(index, count)
            .disabled(disabled)
            .guarded();
        let levels = self.look(
            id,
            Shown {
                disabled,
                ..Shown::default()
            },
        );
        let palette = self.env.palette;
        let (fill, rim, ink) = if disabled {
            let faint = palette.fill.faded(DISABLED_FILL);
            (
                faint,
                palette.rim.faded(DISABLED_FILL),
                palette.text_disabled,
            )
        } else {
            let (rest, hover, down) = (palette.fill, palette.fill_hover, palette.fill_pressed);
            let fill = pressable(rest, hover, down, &levels);
            (
                fill,
                palette.rim,
                palette.ink(palette.on_fill, levels.active()),
            )
        };
        let words = self.choice_words(label, rect.width())?;
        let painter = self.painter;
        painter.scaled(rect.center(), press_scale(&levels), || {
            self.surface(rect, RADIUS_ROW, fill, rim);
            let top = rect.top() + (rect.height() - words.size().height) / 2.0;
            let origin = Point::new(rect.left() + CHIP_PAD, self.snap(top));
            painter.text(&words, origin, ink);
            // The ring lies on the surface, not under it.
            self.focus_ring(rect, RADIUS_ROW, levels.focus, true);
            Ok(())
        })
    }
}
