//! Which part of a window shows in the frame, and where in the frame:
//! the pure part of the live view.
//!
//! Two units meet here. The window that is shown is measured in its own
//! pixels, the frame in whatever unit the caller lays out in. At a zoom
//! of 1 all of the window shows, as large as fits, in the middle of the
//! frame. Zoomed in, a part of it fills the frame, and that part never
//! runs over the edge of the window.

use crate::geometry::{Point, Rect, Size};
use crate::theme::live_view::{ZOOM_MAX, ZOOM_SLACK};

/// How the user looks at a window: how far in, and at what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    zoom: f32,
    /// The place in the window that is in the middle of the frame, as a
    /// share of its width and height.
    center: Point,
}

/// A part of the window and where it goes in the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// In pixels of the window.
    pub part: Rect,
    /// In the unit of the frame.
    pub at: Rect,
}

/// Less of a window than this lies outside the frame: nothing does.
const NO_ROOM: f32 = 0.01;
const MIDDLE: Point = Point::new(0.5, 0.5);

impl View {
    /// All of the window.
    pub const WHOLE: Self = Self {
        zoom: 1.0,
        center: MIDDLE,
    };

    pub const fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn is_whole(&self) -> bool {
        self.zoom <= 1.0
    }

    pub fn is_closest(&self) -> bool {
        self.zoom >= ZOOM_MAX
    }

    /// What shows of a window of `source` pixels in `frame`. `None` when
    /// either of them has no size.
    pub fn placement(&self, source: Size, frame: Rect) -> Option<Placement> {
        let scale = self.scale(source, frame.size)?;
        let part = Size::new(
            (frame.width() / scale).min(source.width),
            (frame.height() / scale).min(source.height),
        );
        let place = |center: f32, part: f32, whole: f32| {
            let most = whole - part;
            // Whatever rounding left of it is no room to move in.
            if most < NO_ROOM {
                0.0
            } else {
                (center * whole - part / 2.0).clamp(0.0, most)
            }
        };
        let size = Size::new(part.width * scale, part.height * scale);
        let center = frame.center();
        Some(Placement {
            part: Rect::new(
                place(self.center.x, part.width, source.width),
                place(self.center.y, part.height, source.height),
                part.width,
                part.height,
            ),
            at: Rect::new(
                center.x - size.width / 2.0,
                center.y - size.height / 2.0,
                size.width,
                size.height,
            ),
        })
    }

    /// Zooms in by `factor`, or out when it is below 1. What is at `at`
    /// in the frame stays there as far as the edges of the window allow.
    #[must_use]
    pub fn zoomed(&self, factor: f32, at: Point, source: Size, frame: Rect) -> Self {
        let Some(before) = self.placement(source, frame) else {
            return *self;
        };
        let wanted = self.zoom * factor;
        if !wanted.is_finite() || wanted <= 1.0 + ZOOM_SLACK {
            return Self::WHOLE;
        }
        let zoom = wanted.min(ZOOM_MAX);
        let held = Self { zoom, ..*self };
        let Some(scale) = held.scale(source, frame.size) else {
            return *self;
        };
        // The place in the window under the pointer, and from there back
        // to what has to be in the middle for it to stay under it.
        let at = Point::new(
            at.x.clamp(before.at.left(), before.at.right()),
            at.y.clamp(before.at.top(), before.at.bottom()),
        );
        let share = before.part.width() / before.at.width();
        let under = Point::new(
            before.part.left() + (at.x - before.at.left()) * share,
            before.part.top() + (at.y - before.at.top()) * share,
        );
        let middle = frame.center();
        let center = Point::new(
            (under.x - (at.x - middle.x) / scale) / source.width,
            (under.y - (at.y - middle.y) / scale) / source.height,
        );
        Self { zoom, center }.within(source, frame)
    }

    /// Moves what shows along with the pointer: `dx` and `dy` in the unit
    /// of the frame, positive to the right and down. It stops at the
    /// edges of the window.
    #[must_use]
    pub fn moved(&self, dx: f32, dy: f32, source: Size, frame: Rect) -> Self {
        let Some(scale) = self.scale(source, frame.size) else {
            return *self;
        };
        let center = Point::new(
            self.center.x - dx / scale / source.width,
            self.center.y - dy / scale / source.height,
        );
        if !center.x.is_finite() || !center.y.is_finite() {
            return *self;
        }
        Self { center, ..*self }.within(source, frame)
    }

    /// How large one pixel of the window is in the frame.
    fn scale(&self, source: Size, frame: Size) -> Option<f32> {
        let usable = |size: Size| size.width > 0.0 && size.height > 0.0;
        if !usable(source) || !usable(frame) {
            return None;
        }
        let fits = (frame.width / source.width).min(frame.height / source.height);
        Some(fits * self.zoom)
    }

    /// The same view with its middle where it really is once the edges
    /// of the window have had their say, so that a movement back starts
    /// at once and not after a dead stretch.
    fn within(self, source: Size, frame: Rect) -> Self {
        let Some(placed) = self.placement(source, frame) else {
            return self;
        };
        let middle = placed.part.center();
        Self {
            center: Point::new(middle.x / source.width, middle.y / source.height),
            ..self
        }
    }
}

impl Default for View {
    fn default() -> Self {
        Self::WHOLE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: Size = Size::new(1_600.0, 1_200.0);
    const FRAME: Rect = Rect::new(100.0, 50.0, 320.0, 160.0);
    const MIDDLE_OF_FRAME: Point = Point::new(260.0, 130.0);

    fn placed(view: &View) -> Placement {
        view.placement(SOURCE, FRAME).unwrap()
    }

    fn near(a: Rect, b: Rect) -> bool {
        [
            (a.left(), b.left()),
            (a.top(), b.top()),
            (a.width(), b.width()),
            (a.height(), b.height()),
        ]
        .iter()
        .all(|(a, b)| (a - b).abs() < 0.05)
    }

    /// The place in the window that shows at a point of the frame.
    fn under(view: &View, at: Point) -> Point {
        let Placement { part, at: place } = placed(view);
        let share = part.width() / place.width();
        Point::new(
            part.left() + (at.x - place.left()) * share,
            part.top() + (at.y - place.top()) * share,
        )
    }

    #[test]
    fn at_first_all_of_the_window_fits_in_the_middle() {
        let Placement { part, at } = placed(&View::WHOLE);
        assert!(near(part, Rect::new(0.0, 0.0, 1_600.0, 1_200.0)));
        // As high as the frame, with the same room left on both sides.
        assert!(near(at, Rect::new(153.33, 50.0, 213.33, 160.0)), "{at:?}");
    }

    #[test]
    fn zoomed_in_a_part_fills_the_frame_without_being_stretched() {
        let view = View::WHOLE.zoomed(3.0, MIDDLE_OF_FRAME, SOURCE, FRAME);
        let Placement { part, at } = placed(&view);
        assert!(near(at, FRAME), "{at:?}");
        assert!(near(part, Rect::new(400.0, 400.0, 800.0, 400.0)));
    }

    #[test]
    fn a_little_zoom_uses_the_room_that_was_left_over() {
        let view = View::WHOLE.zoomed(1.2, MIDDLE_OF_FRAME, SOURCE, FRAME);
        let Placement { part, at } = placed(&view);
        assert!((part.width() - 1_600.0).abs() < 0.05);
        assert!((at.width() - 256.0).abs() < 0.05);
        assert!((at.height() - 160.0).abs() < 0.05);
        let stretch = (at.width() / part.width()) / (at.height() / part.height());
        assert!((stretch - 1.0).abs() < 1e-4);
    }

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let at = Point::new(200.0, 90.0);
        let mut view = View::WHOLE.zoomed(2.5, MIDDLE_OF_FRAME, SOURCE, FRAME);
        let before = under(&view, at);
        for factor in [1.2, 1.2, 1.0 / 1.2] {
            view = view.zoomed(factor, at, SOURCE, FRAME);
            let after = under(&view, at);
            assert!((after.x - before.x).abs() < 0.5, "{after:?}");
            assert!((after.y - before.y).abs() < 0.5, "{after:?}");
        }
    }

    #[test]
    fn zoom_stops_at_both_ends() {
        let mut view = View::WHOLE;
        for _ in 0..40 {
            view = view.zoomed(1.5, MIDDLE_OF_FRAME, SOURCE, FRAME);
        }
        assert_eq!(view.zoom(), ZOOM_MAX);
        assert!(view.is_closest() && !view.is_whole());
        for _ in 0..40 {
            view = view.zoomed(1.0 / 1.2, Point::new(110.0, 60.0), SOURCE, FRAME);
        }
        assert_eq!(view, View::WHOLE);
        assert!(view.is_whole());
    }

    #[test]
    fn the_picture_goes_with_the_pointer_and_stops_at_the_edges() {
        let view = View::WHOLE.zoomed(3.0, MIDDLE_OF_FRAME, SOURCE, FRAME);
        let start = placed(&view).part;
        // Forty to the right shows what lies to the left.
        let moved = view.moved(40.0, 0.0, SOURCE, FRAME);
        let part = placed(&moved).part;
        assert!((part.left() - (start.left() - 100.0)).abs() < 0.05);
        assert_eq!(part.top(), start.top());
        let far = view.moved(9_000.0, -9_000.0, SOURCE, FRAME);
        let part = placed(&far).part;
        assert!(near(part, Rect::new(0.0, 800.0, 800.0, 400.0)));
        // The way back starts at once.
        let back = far.moved(-40.0, 0.0, SOURCE, FRAME);
        assert!((placed(&back).part.left() - 100.0).abs() < 0.05);
    }

    #[test]
    fn a_view_that_shows_everything_does_not_move() {
        let moved = View::WHOLE.moved(50.0, 20.0, SOURCE, FRAME);
        assert_eq!(placed(&moved), placed(&View::WHOLE));
    }

    #[test]
    fn a_window_that_changes_size_keeps_the_part_inside_it() {
        let view = View::WHOLE
            .zoomed(3.0, MIDDLE_OF_FRAME, SOURCE, FRAME)
            .moved(-9_000.0, -9_000.0, SOURCE, FRAME);
        let smaller = Size::new(900.0, 1_300.0);
        let part = view.placement(smaller, FRAME).unwrap().part;
        assert!(part.left() >= 0.0 && part.top() >= 0.0);
        assert!(part.right() <= smaller.width + 0.01);
        assert!(part.bottom() <= smaller.height + 0.01);
    }

    #[test]
    fn nothing_shows_without_a_size_or_with_numbers_that_are_none() {
        assert_eq!(View::WHOLE.placement(Size::new(0.0, 10.0), FRAME), None);
        let flat = Rect::new(0.0, 0.0, 10.0, 0.0);
        assert_eq!(View::WHOLE.placement(SOURCE, flat), None);
        let zoomed = View::WHOLE.zoomed(f32::NAN, MIDDLE_OF_FRAME, SOURCE, FRAME);
        assert_eq!(zoomed, View::WHOLE);
        assert_eq!(View::WHOLE.moved(f32::NAN, 0.0, SOURCE, FRAME), View::WHOLE);
    }
}
