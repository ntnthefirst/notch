//! Checklist boxes in the text of a field.
//!
//! The text says `[ ]` or `[x]`; the field lays it out with the same
//! number of bytes, so every place in it stays where it was, and draws a
//! box over the mark. Both kinds are laid out as `[ ]`, so the items of a
//! list line up whether they are done or not.

use std::borrow::Cow;
use std::ops::Range;

use super::Field;
use crate::geometry::{Point, Rect, Size};
use crate::icons::Icon;
use crate::render::Result;
use crate::render::text::Layout;
use crate::theme::kit::{CHIP, TICK_RADIUS, TICK_SHARE};
use crate::ui::Ui;
use crate::ui::icon::{self, Symbol};
use crate::ui::layout::pixels;

/// One box, as places in the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tick {
    /// The three bytes `[ ]` or `[x]`.
    pub mark: Range<usize>,
    /// What stands behind it.
    pub item: Range<usize>,
    pub done: bool,
}

/// Finds the boxes of a text, from top to bottom.
pub type Ticks = fn(&str) -> Vec<Tick>;

/// `text` as it is laid out: with every box empty, or as stars. Either way
/// it has as many bytes, so every place in it stays where it was.
pub(super) fn shown(text: &str, ticks: Option<Ticks>, masked: bool) -> Cow<'_, str> {
    if masked {
        return Cow::Owned("*".repeat(text.len()));
    }
    let done: Vec<usize> = ticks
        .map(|ticks| ticks(text))
        .unwrap_or_default()
        .iter()
        .filter(|tick| tick.done)
        .map(|tick| tick.mark.start + 1)
        .collect();
    if done.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut bytes = text.as_bytes().to_vec();
    for at in done {
        if let Some(byte @ (b'x' | b'X')) = bytes.get_mut(at) {
            *byte = b' ';
        }
    }
    // One ASCII byte for another keeps the text whole.
    String::from_utf8(bytes).map_or(Cow::Borrowed(text), Cow::Owned)
}

impl Ui<'_> {
    /// Draws the boxes over their marks, and sets the items that are done
    /// back. Returns where each box takes the pointer.
    pub(super) fn field_ticks(
        &mut self,
        field: &Field<'_>,
        layout: &Layout,
        origin: Point,
        focused: bool,
    ) -> Result<Vec<(Rect, usize)>> {
        let Some(ticks) = field.ticks else {
            return Ok(Vec::new());
        };
        let selection = field.editor.selection();
        let selected = |range: &Range<usize>| {
            focused && selection.start < range.end && range.start < selection.end
        };
        let mut places = Vec::new();
        for tick in ticks(field.editor.text()) {
            layout.selection(tick.mark.clone(), self.rects)?;
            let Some(mark) = self.rects.first() else {
                continue;
            };
            let mark = self.snap_rect(mark.moved(origin.x, origin.y));
            self.tick(mark, tick.done, selected(&tick.mark))?;
            let target = Size::new(CHIP.max(mark.width()), mark.height());
            places.push((mark.centered(target), tick.mark.start));
            if tick.done && !selected(&tick.item) {
                self.set_back(layout, tick.item, origin)?;
            }
        }
        Ok(places)
    }

    /// One box where its mark stands.
    fn tick(&mut self, mark: Rect, done: bool, selected: bool) -> Result<()> {
        let palette = self.env.palette;
        let painter = self.painter;
        painter.fill_rect(mark, palette.shell);
        if selected {
            painter.fill_rect(mark, palette.selection);
        }
        let side = mark.width().min(mark.height() * TICK_SHARE);
        let place = Rect::new(mark.left(), mark.top(), side, mark.height());
        let square = self.snap_rect(place.centered(Size::new(side, side)));
        if done {
            painter.fill_rounded(square, TICK_RADIUS, palette.accent_fill);
            let check = Symbol::Icon(Icon::Check);
            icon::paint(painter.canvas(), check, square, palette.on_accent, 0.0)?;
        } else {
            let width = pixels(1.0, self.env.scale);
            let inside = square.grown(-width / 2.0);
            painter.stroke_rounded(inside, TICK_RADIUS, width, palette.text_tertiary);
        }
        Ok(())
    }

    /// Draws an item that is done again, faintly.
    fn set_back(&mut self, layout: &Layout, item: Range<usize>, origin: Point) -> Result<()> {
        let palette = self.env.palette;
        let painter = self.painter;
        layout.selection(item, self.rects)?;
        for rect in self.rects.iter() {
            let rect = self.snap_rect(rect.moved(origin.x, origin.y));
            painter.clip(rect, || {
                painter.fill_rect(rect, palette.shell);
                painter.text(layout, origin, palette.text_tertiary);
                Ok(())
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(text: &str) -> Vec<Tick> {
        text.match_indices("[x]")
            .map(|(at, _)| Tick {
                mark: at..at + 3,
                item: at + 3..text.len(),
                done: true,
            })
            .collect()
    }

    #[test]
    fn a_done_box_is_laid_out_as_an_empty_one_of_the_same_length() {
        let text = "\u{e9} [x] melk";
        assert_eq!(shown(text, Some(boxes), false), "\u{e9} [ ] melk");
        assert_eq!(shown(text, None, false), text);
        assert!(matches!(
            shown("melk", Some(boxes), false),
            Cow::Borrowed(_)
        ));
        // A star for every byte: the places stay, and nothing can be read.
        assert_eq!(shown("m\u{e9}lk", Some(boxes), true), "*****");
    }
}
