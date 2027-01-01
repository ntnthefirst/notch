//! A text field: draws what an editor holds, and hands keys and the
//! pointer to that editor. The text, the caret, the selection and every
//! rule about them belong to the [`Editor`]; the field knows where the
//! text stands on screen, which is what the editor cannot know.

mod input;
mod memory;
mod ticks;
mod view;

use std::ops::Range;

use self::view::{blink, edges};
use super::context::Shown;
use super::layout::{Insets, pixels};
use super::{Id, Role, Ui, Value};
use crate::edit::{Editor, Mode};
use crate::geometry::{Point, Rect};
use crate::render::Result;
use crate::render::text::{Fit, Layout, TextAlign};
use crate::theme::kit::{
    CARET, COMPOSITION_DROP, COMPOSITION_LINE, DISABLED_FILL, FIELD_PAD, FIELD_PAD_VERTICAL,
    RADIUS_SMALL,
};
use crate::theme::typography::BODY;
use crate::theme::{Color, TextStyle};

pub use self::input::{Stroke, Typed};
pub(super) use self::input::{key, point};
pub(super) use self::memory::Memory;
pub use self::ticks::{Tick, Ticks};

/// The most lines of a placeholder in a field of several lines.
const PLACEHOLDER_LINES: u32 = 2;

/// A text field around an editor. Whether it has one line or several is
/// the editor's [`Mode`].
#[derive(Clone, Copy, Debug)]
pub struct Field<'t> {
    pub name: &'t str,
    /// The text, the caret, the selection and what is being composed.
    pub editor: &'t Editor,
    /// Shown while the field is empty.
    pub placeholder: &'t str,
    pub disabled: bool,
    /// The style the text is set in.
    pub style: TextStyle,
    /// Without a surface of its own, for text that is what a zone is.
    pub plain: bool,
    /// Finds the checklist boxes in a text, when it has them.
    pub ticks: Option<Ticks>,
    /// The text is a secret: a screen reader is only told whether there
    /// is any.
    pub secret: bool,
    /// Nor does it show: every letter is drawn as a star.
    pub masked: bool,
}

impl<'t> Field<'t> {
    pub const fn new(name: &'t str, editor: &'t Editor) -> Self {
        Self {
            name,
            editor,
            placeholder: "",
            disabled: false,
            style: BODY,
            plain: false,
            ticks: None,
            secret: false,
            masked: false,
        }
    }

    pub const fn style(self, style: TextStyle) -> Self {
        Self { style, ..self }
    }

    pub const fn plain(self) -> Self {
        Self {
            plain: true,
            ..self
        }
    }

    pub const fn secret(self) -> Self {
        Self {
            secret: true,
            ..self
        }
    }

    /// A secret that nobody may read along with either.
    pub const fn masked(self) -> Self {
        Self {
            secret: true,
            masked: true,
            ..self
        }
    }

    /// Draws a box where `ticks` finds one, see [`Tick`].
    pub const fn ticks(self, ticks: Ticks) -> Self {
        Self {
            ticks: Some(ticks),
            ..self
        }
    }

    pub const fn placeholder(self, placeholder: &'t str) -> Self {
        Self {
            placeholder,
            ..self
        }
    }

    pub const fn disabled(self, disabled: bool) -> Self {
        Self { disabled, ..self }
    }

    /// Whether the text wraps over several lines instead of scrolling
    /// sideways.
    const fn multiline(&self) -> bool {
        matches!(self.editor.mode(), Mode::MultiLine)
    }

    fn fit(&self, width: f32) -> Fit {
        if self.multiline() {
            Fit::wrap(width)
        } else {
            Fit::FREE
        }
    }
}

impl Ui<'_> {
    /// A text field. It shows a caret and a selection only while it has
    /// the keyboard.
    pub fn text_field(&mut self, id: Id, rect: Rect, field: &Field<'_>) -> Result<()> {
        let rect = self.snap_rect(rect);
        let now = self.env.now;
        let editor = field.editor;
        let room = self.field_box(id, rect, field)?;
        let shown = ticks::shown(editor.text(), field.ticks, field.masked);
        let layout = self
            .text
            .layout(&shown, field.style, field.fit(room.width()))?;
        let focused = self.input.pointing(id).focused && !field.disabled;
        let caret = layout.caret(editor.caret())?;
        let (origin, since, shift) = self.remember(id, field, room, &layout, caret, focused);
        let cut = if field.multiline() { room } else { rect };
        let cut = Rect::new(
            room.left() - CARET,
            cut.top(),
            room.width() + 2.0 * CARET,
            cut.height(),
        );
        let cut = self.snap_rect(cut);
        let fade = edges(shift, layout.size(), room.size, field.multiline());
        let painter = self.painter;
        let mut boxes = Vec::new();
        painter.fade(cut, fade, || {
            self.field_text(field, &layout, origin, focused)?;
            boxes = self.field_ticks(field, &layout, origin, focused)?;
            Ok(())
        })?;
        self.fields
            .get(id, || Memory::new(now))
            .0
            .set_boxes(boxes, cut);
        if focused && !editor.has_selection() {
            // After the fade: a caret at the edge of the field shows in full.
            painter.clip(cut, || {
                self.caret(caret.moved(origin.x, origin.y), since);
                Ok(())
            })?;
        }
        Ok(())
    }

    /// Records the field and draws its surface and, while it is empty,
    /// its placeholder. Returns the room for its text.
    fn field_box(&mut self, id: Id, rect: Rect, field: &Field<'_>) -> Result<Rect> {
        let editor = field.editor;
        let value = if field.secret {
            Value::Secret {
                filled: !editor.is_empty(),
            }
        } else {
            Value::Text {
                len: editor.len(),
                caret: editor.caret(),
                anchor: editor.anchor(),
            }
        };
        self.frame
            .add(id, Role::TextField, rect)
            .name(field.name)
            .value(value)
            .disabled(field.disabled);
        let levels = self.look(
            id,
            Shown {
                disabled: field.disabled,
                focus_always: true,
                ..Shown::default()
            },
        );
        let palette = self.env.palette;
        let fade = if field.disabled { DISABLED_FILL } else { 1.0 };
        if !field.plain {
            self.focus_ring(rect, RADIUS_SMALL, levels.focus, false);
            let (fill, rim) = (palette.fill.faded(fade), palette.rim.faded(fade));
            self.surface(rect, RADIUS_SMALL, fill, rim);
        }
        let (pad, lines) = if field.multiline() {
            (FIELD_PAD_VERTICAL, PLACEHOLDER_LINES)
        } else {
            (0.0, 1)
        };
        let room = rect.inset(Insets::symmetric(FIELD_PAD, pad));
        if editor.is_empty() {
            let ink = palette.text_tertiary;
            self.words(
                room,
                field.placeholder,
                field.style,
                ink,
                lines,
                TextAlign::Start,
            )?;
        }
        Ok(room)
    }

    /// Updates what is kept for the field, and returns where its text is
    /// drawn, since when its caret blinks, and how far the text is moved.
    fn remember(
        &mut self,
        id: Id,
        field: &Field<'_>,
        room: Rect,
        layout: &Layout,
        caret: Rect,
        focused: bool,
    ) -> (Point, f64, Point) {
        let env = self.env;
        let (memory, _) = self.fields.get(id, || Memory::new(env.now));
        memory.place(field, room, layout, caret, focused, env)
    }

    /// The selection, the text on it, and the line under what is being
    /// composed.
    fn field_text(
        &mut self,
        field: &Field<'_>,
        layout: &Layout,
        origin: Point,
        focused: bool,
    ) -> Result<()> {
        let palette = self.env.palette;
        let painter = self.painter;
        let ink = if field.disabled {
            palette.text_disabled
        } else {
            palette.text
        };
        let selection = field.editor.selection();
        let selected = focused && !selection.is_empty();
        if selected {
            layout.selection(selection, self.rects)?;
            for rect in self.rects.iter() {
                painter.fill_rect(
                    self.snap_rect(rect.moved(origin.x, origin.y)),
                    palette.selection,
                );
            }
        }
        painter.text(layout, origin, ink);
        if selected && palette.on_selection != ink {
            // Where the theme gives selected text a colour of its own,
            // the text is drawn once more inside the selection.
            for rect in self.rects.iter() {
                let rect = self.snap_rect(rect.moved(origin.x, origin.y));
                painter.clip(rect, || {
                    painter.fill_rect(rect, palette.selection);
                    painter.text(layout, origin, palette.on_selection);
                    Ok(())
                })?;
            }
        }
        if let Some(composition) = field.editor.composition() {
            self.composition_line(layout, composition, origin, ink)?;
        }
        Ok(())
    }

    /// The line under the part an input method is still composing.
    fn composition_line(
        &mut self,
        layout: &Layout,
        composition: Range<usize>,
        origin: Point,
        ink: Color,
    ) -> Result<()> {
        layout.selection(composition, self.rects)?;
        let thickness = pixels(COMPOSITION_LINE, self.env.scale);
        for rect in self.rects.iter() {
            let line = Rect::new(
                rect.left() + origin.x,
                self.snap(rect.bottom() + origin.y + COMPOSITION_DROP),
                rect.width(),
                thickness,
            );
            self.painter.fill_rect(line, ink);
        }
        Ok(())
    }

    /// Draws the caret when it is on, and asks for a frame at the moment
    /// it changes. No timer runs for it: a field that is not drawn, or
    /// does not have the keyboard, asks for nothing.
    fn caret(&mut self, at: Rect, since: f64) {
        let (on, change) = blink(since, self.env.now, self.env.caret_blink);
        if let Some(time) = change {
            self.wake_at(time);
        }
        if on {
            let left = self.snap(at.left() - CARET / 2.0);
            let bar = Rect::new(left, at.top(), CARET, at.height());
            self.painter
                .fill_rounded(bar, CARET / 2.0, self.env.palette.accent);
        }
    }
}

#[cfg(test)]
mod tests;
