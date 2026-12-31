//! One element of the panel as a screen reader is told about it.

use std::fmt;

use super::{Control, Patterns};
use crate::geometry::Rect;
use crate::ui::{Id, Role};

/// Which node this is, the same in every frame.
///
/// It is the id the page gave the element. Two elements of one frame
/// should never share an id, but labels are named after their words and a
/// page can say the same thing twice: `nth` counts such twins in the order
/// they were drawn, so each of them can still be told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub id: Id,
    pub nth: u32,
}

impl Key {
    /// The key of the first, and normally only, element with this id.
    pub const fn of(id: Id) -> Self {
        Self { id, nth: 0 }
    }

    /// The key as the numbers UI Automation tells nodes apart by. The id
    /// is split because those numbers are 32 bits wide.
    pub const fn numbers(self) -> [i32; 3] {
        [
            (self.id.raw() >> 32) as u32 as i32,
            self.id.raw() as u32 as i32,
            self.nth as i32,
        ]
    }
}

/// A rectangle on the screen, in whole pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl PixelRect {
    /// Where `rect`, in DIPs from the corner of the panel, lies on the
    /// screen when that corner is at `origin` and a DIP is `scale` pixels.
    /// Edges go to the nearest pixel, so neighbours still touch.
    pub fn on_screen(rect: Rect, origin: (i32, i32), scale: f32) -> Self {
        if rect.is_empty() {
            return Self::default();
        }
        let pixel = |dips: f32| (dips * scale).round() as i32;
        let (left, top) = (pixel(rect.left()), pixel(rect.top()));
        Self {
            left: origin.0.saturating_add(left),
            top: origin.1.saturating_add(top),
            width: pixel(rect.right()) - left,
            height: pixel(rect.bottom()) - top,
        }
    }

    pub const fn right(&self) -> i32 {
        self.left.saturating_add(self.width)
    }

    pub const fn bottom(&self) -> i32 {
        self.top.saturating_add(self.height)
    }

    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right() && y >= self.top && y < self.bottom()
    }

    /// Whether all of `inner` lies within this rectangle. Nothing at all
    /// lies within everything.
    pub const fn holds(&self, inner: &Self) -> bool {
        inner.is_empty()
            || (inner.left >= self.left
                && inner.top >= self.top
                && inner.right() <= self.right()
                && inner.bottom() <= self.bottom())
    }
}

/// What a node holds.
#[derive(Clone, PartialEq)]
pub enum Held {
    Nothing,
    /// On or off.
    Toggle(bool),
    /// A number between two ends. A `step` of zero means any value.
    Range {
        now: f64,
        min: f64,
        max: f64,
        step: f64,
    },
    /// The text of a field.
    Text(String),
    /// A field whose text is a secret, with what is said instead of it:
    /// that something is filled in, or nothing.
    Protected(&'static str),
}

impl fmt::Debug for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nothing => f.write_str("Nothing"),
            Self::Toggle(on) => f.debug_tuple("Toggle").field(on).finish(),
            Self::Range { now, min, max, .. } => write!(f, "Range({now} in {min}..{max})"),
            // The text can be a note: it stays out of anything that may
            // end up in a log.
            Self::Text(text) => write!(f, "Text({} bytes)", text.len()),
            Self::Protected(_) => f.write_str("Protected"),
        }
    }
}

/// One element of the panel, copied out of a frame: nothing in it points
/// back into the page it came from.
#[derive(Clone, PartialEq)]
pub struct Node {
    pub key: Key,
    pub role: Role,
    pub control: Control,
    /// What a screen reader calls this kind of control, for one that UI
    /// Automation has no kind of its own for. Empty for all others.
    pub kind: &'static str,
    pub patterns: Patterns,
    /// What a screen reader says for it. Never empty for a control the
    /// keyboard can reach.
    pub name: String,
    /// What more there is to say: the words of its tooltip.
    pub help: String,
    pub held: Held,
    pub enabled: bool,
    /// Whether the keyboard can go to it.
    pub focusable: bool,
    /// Whether the keyboard is on it.
    pub focused: bool,
    pub selected: bool,
    /// Its place in its set, counted from one, and the size of the set.
    pub place: Option<(u32, u32)>,
    /// The part of it that shows, on the screen.
    pub rect: PixelRect,
    /// Nothing of it shows: a scroll area has it out of view.
    pub offscreen: bool,
    /// Its name is news that is said when it changes: where announcements
    /// go on a system that has no other way to make one.
    pub live: bool,
    /// The node it is part of, by its place in the tree; `None` for a
    /// node that lies directly on the panel.
    pub parent: Option<usize>,
    /// The nodes that are part of it, in the order they were drawn.
    pub children: Vec<usize>,
}

impl Node {
    /// Whether what it holds can only be read, now or ever.
    pub const fn is_read_only(&self) -> bool {
        !(self.enabled && matches!(self.role, Role::Slider | Role::TextField))
    }
}

impl fmt::Debug for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Names can be the title of a note or the sender of a message:
        // they stay out of anything that may end up in a log.
        f.debug_struct("Node")
            .field("key", &self.key)
            .field("role", &self.role)
            .field("control", &self.control)
            .field("held", &self.held)
            .field("rect", &self.rect)
            .field("children", &self.children.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_keys_have_different_numbers() {
        let key = Key {
            id: Id::new("a"),
            nth: 7,
        };
        let [high, low, nth] = key.numbers();
        let id = (u64::from(high as u32) << 32) | u64::from(low as u32);
        assert_eq!((id, nth), (key.id.raw(), 7));
        assert_ne!(Key::of(Id::new("a")).numbers(), key.numbers());
        assert_ne!(
            Key::of(Id::new("a")).numbers(),
            Key::of(Id::new("b")).numbers()
        );
    }

    #[test]
    fn a_rectangle_goes_to_whole_pixels_at_every_scale() {
        let rect = Rect::new(10.0, 20.0, 30.5, 8.0);
        let at = |scale| {
            let found = PixelRect::on_screen(rect, (100, -50), scale);
            (found.left, found.top, found.width, found.height)
        };
        assert_eq!(at(1.0), (110, -30, 31, 8));
        assert_eq!(at(1.5), (115, -20, 46, 12));
        assert_eq!(at(2.0), (120, -10, 61, 16));
    }

    #[test]
    fn neighbours_in_dips_stay_neighbours_in_pixels() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
            let left = PixelRect::on_screen(Rect::new(0.0, 0.0, 33.3, 10.0), (0, 0), scale);
            let right = PixelRect::on_screen(Rect::new(33.3, 0.0, 20.0, 10.0), (0, 0), scale);
            assert_eq!(left.right(), right.left, "at {scale}");
        }
    }

    #[test]
    fn nothing_stays_nothing_on_the_screen() {
        let none = PixelRect::on_screen(Rect::EMPTY, (300, 200), 2.0);
        assert!(none.is_empty());
        assert_eq!(none, PixelRect::default());
        assert!(!none.contains(0, 0));
    }

    #[test]
    fn a_rectangle_holds_what_lies_within_it() {
        let square = |left, side| PixelRect {
            left,
            top: left,
            width: side,
            height: side,
        };
        let (outer, inner) = (square(0, 100), square(90, 10));
        assert!(outer.holds(&inner));
        assert!(outer.holds(&PixelRect::default()));
        assert!(!inner.holds(&outer));
        assert!(!outer.holds(&square(91, 10)));
        assert!(outer.contains(99, 99));
        assert!(!outer.contains(100, 99));
    }

    #[test]
    fn what_a_field_holds_is_not_printed() {
        let held = Held::Text("geheim".to_owned());
        assert!(!format!("{held:?}").contains("geheim"));
    }
}
