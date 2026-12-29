//! The three targets that appear when files are dragged to the top edge:
//! Keep, Convert and To your phone.
//!
//! This is the logic only: which target the pointer is over, how each one
//! should look, what the pointer shows, and what a drop means. The answer
//! to a drop is plain data; the pages that act on it live elsewhere.
//!
//! Dragged text has no targets. It can be dropped anywhere on the panel
//! and becomes a note.

use std::fmt;
use std::path::PathBuf;

use super::payload::{Feedback, Offer, Payload};
use crate::geometry::{Point, Size};
use crate::strings::Text;
use crate::theme::shelf::TARGET_GAP;

#[cfg(test)]
mod tests;

/// One of the three places to drop files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// Put the files on the shelf.
    Keep,
    /// Turn the files into another format.
    Convert,
    /// Offer the files to a phone.
    Phone,
}

impl Target {
    /// The targets from left to right.
    pub const ALL: [Self; 3] = [Self::Keep, Self::Convert, Self::Phone];

    /// The word on the target.
    pub const fn title(self) -> Text {
        match self {
            Self::Keep => Text::ShelfKeep,
            Self::Convert => Text::ShelfConvert,
            Self::Phone => Text::ShelfToPhone,
        }
    }

    /// What the pointer shows over this target. Keeping only remembers
    /// where the files are, which is what the link arrow says. The other
    /// two make something new and leave the files alone: a copy.
    pub const fn feedback(self) -> Feedback {
        match self {
            Self::Keep => Feedback::Link,
            Self::Convert | Self::Phone => Feedback::Copy,
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::Keep => 0,
            Self::Convert => 1,
            Self::Phone => 2,
        }
    }
}

/// A rectangle in DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub origin: Point,
    pub size: Size,
}

impl Area {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    /// Whether the point lies in the rectangle. The left and top edges
    /// belong to it, the right and bottom ones do not, so that rectangles
    /// side by side never both claim a point.
    pub fn contains(&self, point: Point) -> bool {
        let (dx, dy) = (point.x - self.origin.x, point.y - self.origin.y);
        dx >= 0.0 && dy >= 0.0 && dx < self.size.width && dy < self.size.height
    }
}

/// Where the three targets are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    areas: [Area; 3],
}

impl Layout {
    pub const fn new(keep: Area, convert: Area, phone: Area) -> Self {
        Self {
            areas: [keep, convert, phone],
        }
    }

    /// Three targets of equal width side by side, filling `bounds` with a
    /// gap between them.
    pub fn row(bounds: Area) -> Self {
        let count = Target::ALL.len() as f32;
        let width = ((bounds.size.width - TARGET_GAP * (count - 1.0)) / count).max(0.0);
        let area = |target: Target| {
            let x = bounds.origin.x + (width + TARGET_GAP) * target.index() as f32;
            Area::new(x, bounds.origin.y, width, bounds.size.height)
        };
        Self::new(
            area(Target::Keep),
            area(Target::Convert),
            area(Target::Phone),
        )
    }

    pub const fn area(&self, target: Target) -> Area {
        self.areas[target.index()]
    }

    /// The target under a point, if any.
    pub fn at(&self, point: Point) -> Option<Target> {
        Target::ALL
            .into_iter()
            .find(|target| self.area(*target).contains(point))
    }
}

/// How a target should look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    /// The pointer is over none of the targets.
    Resting,
    /// The pointer is over this target: a drop lands here.
    Over,
    /// The pointer is over another target.
    Aside,
}

/// What a drop asks for.
#[derive(Clone, PartialEq, Eq)]
pub enum Action {
    /// Put these files on the shelf.
    Keep(Vec<PathBuf>),
    /// Open the convert page with these files.
    Convert(Vec<PathBuf>),
    /// Open the phone page and offer these files.
    SendToPhone(Vec<PathBuf>),
    /// Make a note of this text.
    Note(String),
}

/// What the host does after the pointer moved during a drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    /// What the pointer should show.
    pub feedback: Feedback,
    /// The look of a target changed: draw again.
    pub redraw: bool,
}

/// Follows one drag over the panel, from entering to leaving or dropping.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DropZone {
    dragging: Option<Dragging>,
    over: Option<Target>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dragging {
    Files,
    Text,
}

impl DropZone {
    /// A drag entered the panel. Returns whether to draw again.
    pub fn enter(&mut self, offer: &Offer) -> bool {
        let before = (self.shows_targets(), self.over);
        self.over = None;
        self.dragging = match offer {
            Offer::Files(paths) if paths.is_empty() => None,
            Offer::Files(_) => Some(Dragging::Files),
            Offer::Text => Some(Dragging::Text),
        };
        before != (self.shows_targets(), self.over)
    }

    /// The pointer moved to `point` during the drag.
    pub fn hover(&mut self, layout: &Layout, point: Point) -> Moved {
        let over = match self.dragging {
            Some(Dragging::Files) => layout.at(point),
            Some(Dragging::Text) | None => None,
        };
        let redraw = over != self.over;
        self.over = over;
        let feedback = match self.dragging {
            Some(Dragging::Files) => over.map_or(Feedback::None, Target::feedback),
            Some(Dragging::Text) => Feedback::Copy,
            None => Feedback::None,
        };
        Moved { feedback, redraw }
    }

    /// The drag left the panel or was called off. Returns whether to
    /// draw again.
    pub fn leave(&mut self) -> bool {
        let redraw = self.shows_targets();
        *self = Self::default();
        redraw
    }

    /// Something was dropped at `point`. Gives what the drop asks for, or
    /// nothing when it landed beside the targets. The drag is over either
    /// way.
    pub fn drop(&mut self, layout: &Layout, payload: Payload, point: Point) -> Option<Action> {
        *self = Self::default();
        match payload {
            Payload::Text(text) => (!text.is_empty()).then_some(Action::Note(text)),
            Payload::Files(paths) if paths.is_empty() => None,
            Payload::Files(paths) => Some(match layout.at(point)? {
                Target::Keep => Action::Keep(paths),
                Target::Convert => Action::Convert(paths),
                Target::Phone => Action::SendToPhone(paths),
            }),
        }
    }

    /// Whether the three targets are on screen: while files are dragged
    /// over the panel.
    pub fn shows_targets(&self) -> bool {
        self.dragging == Some(Dragging::Files)
    }

    /// How `target` should look right now.
    pub fn look(&self, target: Target) -> Hover {
        match self.over {
            None => Hover::Resting,
            Some(over) if over == target => Hover::Over,
            Some(_) => Hover::Aside,
        }
    }
}

// The text of a note must never reach a log, and paths can be private
// too, so a debug print only counts.
impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Keep(paths) => write!(f, "Keep({})", paths.len()),
            Self::Convert(paths) => write!(f, "Convert({})", paths.len()),
            Self::SendToPhone(paths) => write!(f, "SendToPhone({})", paths.len()),
            Self::Note(text) => write!(f, "Note({} bytes)", text.len()),
        }
    }
}

impl Action {
    /// What the program the drop came from is told.
    pub const fn feedback(&self) -> Feedback {
        match self {
            Self::Keep(_) => Target::Keep.feedback(),
            Self::Convert(_) => Target::Convert.feedback(),
            Self::SendToPhone(_) => Target::Phone.feedback(),
            Self::Note(_) => Feedback::Copy,
        }
    }
}
