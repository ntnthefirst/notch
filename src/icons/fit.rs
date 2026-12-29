//! Where an icon lands on the canvas: its square in the rectangle it was
//! given, the width of its lines, and the pixels its stems snap to.

use super::data::Glyph;
use super::snap::Axis;
use crate::geometry::{Point, Rect};
use crate::theme::icons::{
    GRID, STROKE_BASE, STROKE_LARGEST_SIDE, STROKE_PER_DIP, STROKE_SMALLEST_SIDE,
};

/// The line width in DIPs for an icon with a side of `side` DIPs.
pub fn stroke_width(side: f32) -> f32 {
    let reference = side.clamp(STROKE_SMALLEST_SIDE, STROKE_LARGEST_SIDE);
    (STROKE_BASE + reference * STROKE_PER_DIP) * (side / reference)
}

/// The square an icon is drawn in, on the pixels of one canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Top-left corner of the square in pixels, on a whole pixel.
    origin: Point,
    /// Pixels per grid unit.
    unit: f32,
    /// Pixels per DIP.
    scale: f32,
    /// Line width in DIPs.
    stroke: f32,
}

impl Frame {
    /// The largest square that fits in the middle of `rect`, on a canvas
    /// with `scale` pixels per DIP.
    pub fn new(rect: Rect, scale: f32) -> Self {
        let side = rect.size.width.min(rect.size.height).max(0.0);
        let centre = rect.center();
        // Half up, so that neighbours that share an edge round alike.
        let pixel = |dips: f32| ((dips - side / 2.0) * scale + 0.5).floor();
        Self {
            origin: Point::new(pixel(centre.x), pixel(centre.y)),
            unit: side * scale / GRID,
            scale,
            stroke: stroke_width(side),
        }
    }

    /// Line width in DIPs.
    pub fn stroke(&self) -> f32 {
        self.stroke
    }

    /// The square itself, in DIPs.
    pub fn square(&self) -> Rect {
        let side = GRID * self.unit / self.scale;
        Rect::new(
            self.origin.x / self.scale,
            self.origin.y / self.scale,
            side,
            side,
        )
    }

    /// How the grid of `glyph` lands on the pixels.
    pub fn axes(&self, glyph: &Glyph) -> (Axis, Axis) {
        let line = self.stroke * self.scale;
        (
            Axis::new(glyph.stems_x, self.origin.x, self.unit, line),
            Axis::new(glyph.stems_y, self.origin.y, self.unit, line),
        )
    }

    /// From pixels to the DIPs the canvas draws in.
    pub fn dips(&self, pixels: Point) -> Point {
        Point::new(pixels.x / self.scale, pixels.y / self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::Icon;

    #[test]
    fn lines_are_as_wide_as_the_rule_says() {
        assert_eq!(stroke_width(16.0), 1.25);
        assert_eq!(stroke_width(20.0), 1.5);
        assert_eq!(stroke_width(24.0), 1.75);
        assert_eq!(stroke_width(32.0), 2.25);
    }

    #[test]
    fn beyond_the_range_lines_scale_with_the_icon() {
        assert_eq!(stroke_width(6.0), stroke_width(12.0) / 2.0);
        assert_eq!(stroke_width(96.0), stroke_width(48.0) * 2.0);
        assert_eq!(stroke_width(0.0), 0.0);
        // Within it they grow, but slower than the icon.
        let mut before = stroke_width(12.0);
        for side in 13..=48 {
            let here = stroke_width(side as f32);
            assert!(here > before);
            assert!(here / (side as f32) < before / (side as f32 - 1.0));
            before = here;
        }
    }

    #[test]
    fn the_square_sits_in_the_middle_on_whole_pixels() {
        let frame = Frame::new(Rect::new(10.0, 20.0, 40.0, 24.0), 1.0);
        assert_eq!(frame.square(), Rect::new(18.0, 20.0, 24.0, 24.0));
        // A position between two pixels goes to a whole one.
        let frame = Frame::new(Rect::new(10.3, 20.6, 16.0, 16.0), 1.0);
        assert_eq!(frame.square(), Rect::new(10.0, 21.0, 16.0, 16.0));
        // At 150% a whole pixel is two thirds of a DIP.
        let frame = Frame::new(Rect::new(1.0, 1.0, 16.0, 16.0), 1.5);
        assert_eq!(frame.square(), Rect::new(4.0 / 3.0, 4.0 / 3.0, 16.0, 16.0));
    }

    #[test]
    fn an_empty_rectangle_gives_an_empty_square() {
        let frame = Frame::new(Rect::new(5.0, 5.0, 0.0, 10.0), 2.0);
        assert_eq!(frame.square().size.width, 0.0);
        assert_eq!(frame.stroke(), 0.0);
    }

    #[test]
    fn stems_land_where_lines_of_that_width_are_sharp() {
        // At 16 pixels the line is 1.25 wide: its middle belongs in the
        // middle of a pixel. At 24 it is 1.75: on the border of two.
        for (side, part) in [(16.0, 0.5), (24.0, 0.0)] {
            let frame = Frame::new(Rect::new(0.0, 0.0, side, side), 1.0);
            let (x, y) = frame.axes(Icon::Add.outline());
            let centre = Point::new(x.place(12.0), y.place(12.0));
            assert_eq!(centre.x - centre.x.floor(), part, "side {side}");
            assert_eq!(centre.y - centre.y.floor(), part, "side {side}");
        }
    }
}
