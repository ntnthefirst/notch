//! A segmented control: a few choices side by side, one of them chosen.

use super::context::Shown;
use super::layout::equal_columns;
use super::{Id, Role, Ui};
use crate::geometry::{Rect, Size};
use crate::render::Result;
use crate::render::text::TextAlign;
use crate::theme::kit::{DISABLED_FILL, SEGMENT_INSET, SPACE_TIGHT};
use crate::theme::typography::BODY;

impl Ui<'_> {
    /// A segmented control called `name` with one segment per label, all
    /// equally wide. The segment `chosen`, from zero, is marked by a
    /// piece that slides to it. Segment `n` is the element `id.item(n)`.
    pub fn segmented(
        &mut self,
        id: Id,
        rect: Rect,
        name: &str,
        labels: &[&str],
        chosen: usize,
        disabled: bool,
    ) -> Result<()> {
        let rect = self.snap_rect(rect);
        let palette = self.env.palette;
        let radius = rect.height() / 2.0;
        let fade = if disabled { DISABLED_FILL } else { 1.0 };
        self.surface(
            rect,
            radius,
            palette.fill.faded(fade),
            palette.rim.faded(fade),
        );
        let inner = rect.grown(-SEGMENT_INSET);
        let slot = |index: f32| {
            let first = equal_columns(inner, 0.0, labels.len(), 0);
            first.moved(first.width() * index, 0.0)
        };
        let place = self.look(
            id,
            Shown {
                disabled,
                value: chosen as f32,
                ..Shown::default()
            },
        );
        if chosen < labels.len() {
            let piece = self.snap_rect(slot(place.value));
            self.surface(
                piece,
                piece.height() / 2.0,
                palette.piece.faded(fade),
                palette.piece_rim.faded(fade),
            );
        }
        self.frame
            .add(id, Role::TabList, rect)
            .name(name)
            .disabled(disabled);
        self.frame.open(id);
        let drawn = self.segments(id, &slot, labels, chosen, disabled);
        self.frame.close();
        drawn
    }

    fn segments(
        &mut self,
        id: Id,
        slot: &impl Fn(f32) -> Rect,
        labels: &[&str],
        chosen: usize,
        disabled: bool,
    ) -> Result<()> {
        let palette = self.env.palette;
        for (index, label) in labels.iter().enumerate() {
            let part = id.item(index as u64);
            let rect = self.snap_rect(slot(index as f32));
            let is_chosen = index == chosen;
            self.frame
                .add(part, Role::Tab, rect)
                .name(label)
                .selected(is_chosen)
                .position(index, labels.len())
                .disabled(disabled);
            let levels = self.look(
                part,
                Shown {
                    disabled,
                    on: is_chosen,
                    ..Shown::default()
                },
            );
            let radius = rect.height() / 2.0;
            self.focus_ring(rect, radius, levels.focus, true);
            let on = levels.on.clamp(0.0, 1.0);
            // A segment that is not chosen answers the pointer fainter
            // than the piece that marks the chosen one, or it would look
            // like a second choice.
            let free = 1.0 - on;
            let touched = palette
                .fill
                .faded(levels.hover)
                .mix(palette.fill_hover, levels.press);
            let edge = palette.rim.faded(levels.hover * free);
            self.surface(rect, radius, touched.faded(free), edge);
            let ink = if disabled {
                palette.text_disabled
            } else {
                let rest = palette.text_secondary.mix(palette.on_fill, levels.hover);
                rest.mix(palette.ink(palette.on_fill, 1.0), on.max(levels.press))
            };
            let room = rect.grown(-SPACE_TIGHT);
            let across = Size::new(room.width(), rect.height());
            let style = self.label_style(label, BODY, across)?;
            self.words(room, label, style, ink, 1, TextAlign::Center)?;
        }
        Ok(())
    }
}
