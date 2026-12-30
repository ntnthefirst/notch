//! The kit a page is drawn with, and what it keeps between frames.

use super::context::{Env, Needs, Ui};
use super::field::{self, Memory, Stroke, Typed};
use super::image::Held;
use super::store::Store;
use super::tooltip::Tip;
use super::visuals::Visuals;
use super::{Action, Event, Frame, Id, Interaction, Pointed};
use crate::edit::Editor;
use crate::geometry::{Point, Rect};
use crate::render::text::Typesetter;
use crate::render::{Canvas, Painter, Result};

/// Everything that outlives a frame: the typesetter with its cache, the
/// frame that is on screen, where pointer and keyboard are, how far
/// every element is into its states, and the pictures the render target
/// has been handed. One per panel.
pub struct Kit {
    text: Typesetter,
    frame: Frame,
    input: Interaction,
    visuals: Visuals,
    fields: Store<Memory>,
    pictures: Store<Option<Held>>,
    rects: Vec<Rect>,
    tip: Tip,
}

impl Kit {
    pub fn new() -> Result<Self> {
        Ok(Self {
            text: Typesetter::new()?,
            frame: Frame::default(),
            input: Interaction::default(),
            visuals: Visuals::default(),
            fields: Store::default(),
            pictures: Store::default(),
            rects: Vec::new(),
            tip: Tip::default(),
        })
    }

    /// Draws one frame. `page` draws the elements; the tooltip that is
    /// due is drawn on top of them. Besides what `page` returns, the
    /// result says whether another frame is needed and when.
    pub fn paint<T>(
        &mut self,
        canvas: &Canvas<'_>,
        env: &Env<'_>,
        page: impl FnOnce(&mut Ui<'_>) -> Result<T>,
    ) -> Result<(T, Needs)> {
        let painter = Painter::new(canvas)?;
        let size = canvas.size();
        self.frame.clear();
        let mut ui = Ui {
            painter: &painter,
            text: &self.text,
            env,
            frame: &mut self.frame,
            input: &self.input,
            visuals: &mut self.visuals,
            fields: &mut self.fields,
            pictures: &mut self.pictures,
            rects: &mut self.rects,
            bounds: Rect::new(0.0, 0.0, size.width, size.height),
            needs: Needs::default(),
        };
        let drawn = page(&mut ui).and_then(|drawn| {
            self.tip.paint(&mut ui)?;
            Ok(drawn)
        });
        let mut needs = ui.needs;
        // Also after a failure: what was not drawn must not keep moving.
        self.visuals.sweep();
        self.fields.sweep();
        // A picture that is no longer drawn gives its memory back.
        self.pictures.sweep();
        self.input.reconcile(&self.frame, env.now);
        if let Some(due) = self.input.wake_at(&self.frame, env.now) {
            needs.wake(due);
        }
        Ok((drawn?, needs))
    }

    /// Takes in something the user did and says what it asks of the page.
    /// It is resolved against the frame that was drawn last: what the
    /// user saw when they did it.
    pub fn handle(&mut self, event: Event, now: f64) -> Action {
        self.input.handle(&self.frame, event, now)
    }

    /// The frame that was drawn last: every element, where it is and in
    /// what state.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    pub fn interaction(&self) -> &Interaction {
        &self.input
    }

    /// For giving the keyboard to an element, and for forcing states in
    /// pictures of the kit.
    pub fn interaction_mut(&mut self) -> &mut Interaction {
        &mut self.input
    }

    /// The typesetter, for the text size setting of Windows and for
    /// measuring text outside a frame.
    pub fn typesetter(&self) -> &Typesetter {
        &self.text
    }

    /// Hands a key to the editor behind the text field `id`, and says
    /// what is left for the page to do. The field translates: lines are
    /// the ones it showed in the last frame.
    pub fn type_key(&mut self, id: Id, editor: &mut Editor, stroke: Stroke) -> Typed {
        field::key(self.fields.peek_mut(id), &self.text, editor, stroke)
    }

    /// Hands what the pointer did on the text field `id`, as an
    /// [`Action::Point`] reports it, to the editor behind it. `shift` is
    /// whether Shift is held, which stretches the selection to the press.
    pub fn point_text(&mut self, id: Id, editor: &mut Editor, pointed: Pointed, shift: bool) {
        if let Some(memory) = self.fields.peek(id) {
            field::point(memory, &self.text, editor, pointed, shift);
        }
    }

    /// The place in `text` that a point of the panel is nearest to, when
    /// `text` is what the text field `id` showed in the last frame.
    pub fn text_index_at(&self, id: Id, text: &str, point: Point) -> Option<usize> {
        let memory = self.fields.peek(id)?;
        memory.index_at(&self.text, text, point)
    }

    /// Where in the text the checklist box under `point` stands, in the
    /// field `id` as it was drawn last.
    pub fn box_at(&self, id: Id, point: Point) -> Option<usize> {
        self.fields.peek(id)?.box_at(point)
    }

    /// Moves the text of the field `id` down by `by` DIPs, as the wheel
    /// does, until the user does something with the text again. Returns
    /// whether it moved.
    pub fn scroll_field(&mut self, id: Id, by: f32) -> bool {
        self.fields
            .peek_mut(id)
            .is_some_and(|memory| memory.scroll(by))
    }

    /// Where the caret of the text field `id` was drawn in the last
    /// frame, for the window of an input method to stand next to.
    pub fn caret_rect(&self, id: Id) -> Option<Rect> {
        Some(self.fields.peek(id)?.caret())
    }

    /// How many pictures the render target holds for the kit: one for
    /// every image that showed its picture in the last frame.
    pub fn pictures(&self) -> usize {
        self.pictures.values().flatten().count()
    }

    /// Lets go of everything that is only needed while the panel shows:
    /// laid-out text, the last frame, pointer and keyboard, pictures.
    ///
    /// A window that replaces its render target calls this first: the
    /// pictures belong to the render target they were handed to, and
    /// cannot be drawn on another.
    pub fn release(&mut self) {
        self.text.release();
        self.frame.clear();
        self.input.reset();
        self.visuals.clear();
        self.fields.clear();
        self.pictures.clear();
        self.rects = Vec::new();
        self.tip = Tip::default();
    }
}

// Whole frames need an image in memory, which only the dev tooling has.
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;
