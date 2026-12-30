//! A text field: draws what an editor holds, and hands keys and the
//! pointer to that editor. The text, the caret, the selection and every
//! rule about them belong to the [`Editor`]; the field knows where the
//! text stands on screen, which is what the editor cannot know.

mod input;
mod view;

use std::ops::Range;

use self::view::{blink, edges, keep_in_view};
use super::context::Shown;
use super::layout::{Insets, pixels};
use super::{Id, Role, Ui, Value};
use crate::edit::{Editor, Mode};
use crate::geometry::{Point, Rect};
use crate::render::Result;
use crate::render::text::{Fit, Layout, TextAlign, Typesetter};
use crate::theme::Color;
use crate::theme::kit::{
    CARET, COMPOSITION_DROP, COMPOSITION_LINE, DISABLED_FILL, FIELD_PAD, FIELD_PAD_VERTICAL,
    RADIUS_SMALL,
};
use crate::theme::typography::BODY;

pub use self::input::{Stroke, Typed};
pub(super) use self::input::{key, point};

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
}

impl<'t> Field<'t> {
    pub const fn new(name: &'t str, editor: &'t Editor) -> Self {
        Self {
            name,
            editor,
            placeholder: "",
            disabled: false,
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

/// The column Up and Down aim for, and the state of the editor it holds
/// for: any other movement or edit makes it stale.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Goal {
    x: f32,
    caret: usize,
    revision: u64,
}

/// What the kit keeps for a field between frames.
pub(super) struct Memory {
    /// How far the text is moved left and up to keep the caret in view.
    shift: Point,
    /// Caret, anchor, the revision of the text, and whether the field had
    /// the keyboard, when the caret last started its blinking anew.
    mark: (usize, usize, u64, bool),
    since: f64,
    /// Where the text was drawn and in what room, for turning a point
    /// back into a place in it.
    origin: Point,
    fit: Fit,
    /// Where the caret was drawn.
    caret: Rect,
    goal: Option<Goal>,
}

impl Memory {
    fn new(now: f64) -> Self {
        Self {
            shift: Point::new(0.0, 0.0),
            mark: (0, 0, 0, false),
            since: now,
            origin: Point::new(0.0, 0.0),
            fit: Fit::FREE,
            caret: Rect::EMPTY,
            goal: None,
        }
    }

    /// The text of the field as it was laid out for drawing.
    fn layout(&self, text: &Typesetter, shown: &str) -> Result<Layout> {
        text.layout(shown, BODY, self.fit)
    }

    /// The byte offset in `shown`, the text the field showed, nearest to
    /// `point` of the panel.
    pub(super) fn index_at(&self, text: &Typesetter, shown: &str, point: Point) -> Option<usize> {
        let layout = self.layout(text, shown).ok()?;
        let within = Point::new(point.x - self.origin.x, point.y - self.origin.y);
        layout.index_at(within).ok()
    }

    /// Where the caret was drawn in the last frame, in the panel.
    pub(super) fn caret(&self) -> Rect {
        self.caret
    }
}

impl Ui<'_> {
    /// A text field. It shows a caret and a selection only while it has
    /// the keyboard.
    pub fn text_field(&mut self, id: Id, rect: Rect, field: &Field<'_>) -> Result<()> {
        let rect = self.snap_rect(rect);
        let editor = field.editor;
        let room = self.field_box(id, rect, field)?;
        let layout = self
            .text
            .layout(editor.text(), BODY, field.fit(room.width()))?;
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
        painter.fade(cut, fade, || {
            self.field_text(field, &layout, origin, focused)
        })?;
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
        self.frame
            .add(id, Role::TextField, rect)
            .name(field.name)
            .value(Value::Text {
                len: editor.len(),
                caret: editor.caret(),
                anchor: editor.anchor(),
            })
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
        self.focus_ring(rect, RADIUS_SMALL, levels.focus, false);
        let (fill, rim) = (palette.fill.faded(fade), palette.rim.faded(fade));
        self.surface(rect, RADIUS_SMALL, fill, rim);
        let (pad, lines) = if field.multiline() {
            (FIELD_PAD_VERTICAL, PLACEHOLDER_LINES)
        } else {
            (0.0, 1)
        };
        let room = rect.inset(Insets::symmetric(FIELD_PAD, pad));
        if editor.is_empty() {
            let ink = palette.text_tertiary;
            self.words(room, field.placeholder, BODY, ink, lines, TextAlign::Start)?;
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
        let now = self.env.now;
        let scale = self.env.scale;
        let editor = field.editor;
        let (memory, _) = self.fields.get(id, || Memory::new(now));
        let mark = (editor.caret(), editor.anchor(), editor.revision(), focused);
        if memory.mark != mark {
            // The caret is on right after anything changed, so it is
            // never off while the user types.
            memory.mark = mark;
            memory.since = now;
        }
        memory.shift = keep_in_view(
            memory.shift,
            caret,
            layout.size(),
            room.size,
            field.multiline(),
        );
        let top = if field.multiline() {
            room.top()
        } else {
            room.top() + (room.height() - layout.line_height()) / 2.0
        };
        let snap = |value: f32| super::layout::snap(value, scale);
        memory.origin = Point::new(
            snap(room.left() - memory.shift.x),
            snap(top - memory.shift.y),
        );
        memory.fit = field.fit(room.width());
        memory.caret = caret.moved(memory.origin.x, memory.origin.y);
        (memory.origin, memory.since, memory.shift)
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
