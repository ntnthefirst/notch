//! What the kit keeps for a text field between frames: how far its text is
//! moved, and where it was drawn.

use super::view::keep_in_view;
use super::{Field, Ticks, ticks};
use crate::geometry::{Point, Rect, Size};
use crate::render::Result;
use crate::render::text::{Fit, Layout, Typesetter};
use crate::theme::TextStyle;
use crate::theme::typography::BODY;
use crate::ui::Env;
use crate::ui::layout::snap;

/// The column Up and Down aim for, and the state of the editor it holds
/// for: any other movement or edit makes it stale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Goal {
    pub(super) x: f32,
    pub(super) caret: usize,
    pub(super) revision: u64,
}

pub(in crate::ui) struct Memory {
    /// How far the text is moved left and up.
    shift: Point,
    /// The furthest it can be moved.
    most: Point,
    /// Caret, anchor, the revision of the text, and whether the field had
    /// the keyboard, when the caret last started its blinking anew.
    mark: (usize, usize, u64, bool),
    since: f64,
    /// Where the text was drawn and how, for turning a point back into a
    /// place in it.
    pub(super) origin: Point,
    room: Size,
    pub(super) fit: Fit,
    style: TextStyle,
    ticks: Option<Ticks>,
    masked: bool,
    /// Where each checklist box takes the pointer, and where in the text
    /// it stands.
    boxes: Vec<(Rect, usize)>,
    /// Where the caret was drawn.
    caret: Rect,
    pub(super) goal: Option<Goal>,
}

impl Memory {
    pub(super) fn new(now: f64) -> Self {
        Self {
            shift: Point::new(0.0, 0.0),
            most: Point::new(0.0, 0.0),
            mark: (0, 0, 0, false),
            since: now,
            origin: Point::new(0.0, 0.0),
            room: Size::new(0.0, 0.0),
            fit: Fit::FREE,
            style: BODY,
            ticks: None,
            masked: false,
            boxes: Vec::new(),
            caret: Rect::EMPTY,
            goal: None,
        }
    }

    /// Takes in a frame of the field. Returns where its text is drawn,
    /// since when its caret blinks, and how far the text is moved.
    pub(super) fn place(
        &mut self,
        field: &Field<'_>,
        room: Rect,
        layout: &Layout,
        caret: Rect,
        focused: bool,
        env: &Env<'_>,
    ) -> (Point, f64, Point) {
        let (now, scale) = (env.now, env.scale);
        let editor = field.editor;
        let mark = (editor.caret(), editor.anchor(), editor.revision(), focused);
        let moved = self.mark != mark || self.room != room.size || self.style != field.style;
        if self.mark != mark {
            // The caret is on right after anything changed, so it is
            // never off while the user types.
            self.mark = mark;
            self.since = now;
        }
        let size = layout.size();
        self.most = Point::new(
            (size.width - room.width()).max(0.0),
            (size.height - room.height()).max(0.0),
        );
        // Only what the user did with the text brings the caret back into
        // view: the wheel may look elsewhere until then.
        if moved {
            let multiline = field.multiline();
            self.shift = keep_in_view(self.shift, caret, size, room.size, multiline);
        } else if field.multiline() {
            self.shift.y = self.shift.y.clamp(0.0, self.most.y);
        }
        let top = if field.multiline() {
            room.top()
        } else {
            room.top() + (room.height() - layout.line_height()) / 2.0
        };
        self.origin = Point::new(
            snap(room.left() - self.shift.x, scale),
            snap(top - self.shift.y, scale),
        );
        self.room = room.size;
        self.fit = field.fit(room.width());
        self.style = field.style;
        self.ticks = field.ticks;
        self.masked = field.masked;
        self.caret = caret.moved(self.origin.x, self.origin.y);
        (self.origin, self.since, self.shift)
    }

    /// Keeps where the boxes of the last frame take the pointer, as far
    /// as they show through `cut`.
    pub(super) fn set_boxes(&mut self, boxes: Vec<(Rect, usize)>, cut: Rect) {
        self.boxes = boxes;
        for (rect, _) in &mut self.boxes {
            *rect = rect.intersection(&cut);
        }
    }

    /// Where in the text the box under `point` stands.
    pub(in crate::ui) fn box_at(&self, point: Point) -> Option<usize> {
        let under = self.boxes.iter().find(|(rect, _)| rect.contains(point));
        under.map(|(_, at)| *at)
    }

    /// Moves a text of several lines down by `by`. Returns whether there
    /// was anywhere to go.
    pub(in crate::ui) fn scroll(&mut self, by: f32) -> bool {
        let before = self.shift.y;
        self.shift.y = (before + by).clamp(0.0, self.most.y);
        self.shift.y != before
    }

    /// The text of the field as it was laid out for drawing.
    pub(super) fn layout(&self, text: &Typesetter, value: &str) -> Result<Layout> {
        let shown = ticks::shown(value, self.ticks, self.masked);
        text.layout(&shown, self.style, self.fit)
    }

    /// The byte offset in `value`, the text the field showed, nearest to
    /// `point` of the panel.
    pub(in crate::ui) fn index_at(
        &self,
        text: &Typesetter,
        value: &str,
        point: Point,
    ) -> Option<usize> {
        let layout = self.layout(text, value).ok()?;
        let within = Point::new(point.x - self.origin.x, point.y - self.origin.y);
        layout.index_at(within).ok()
    }

    /// Where the caret was drawn in the last frame, in the panel.
    pub(in crate::ui) fn caret(&self) -> Rect {
        self.caret
    }
}
