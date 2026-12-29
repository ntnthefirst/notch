//! The icons as data. The build turns every drawing in `assets/icons` into
//! the constants included below; nothing reads an SVG file at run time.

use crate::geometry::{Point, Step, Subpath};

/// One drawing of an icon, on a grid of [`GRID`](crate::theme::icons::GRID)
/// units.
#[derive(Debug)]
pub struct Glyph {
    /// Drawn as lines with round ends and corners.
    pub stroke: &'static [Subpath<'static>],
    /// Filled, by the even-odd rule: a subpath inside another is a hole.
    /// Every subpath here is in `stroke` as well, so a filled shape has the
    /// same outside as its outline.
    pub fill: &'static [Subpath<'static>],
    /// The line that strikes the icon through, when it has one.
    pub slash: Option<(Point, Point)>,
    /// Where vertical lines, the left and right ends of curves and the
    /// middles of dots are. Sorted. The painter puts these on whole pixels.
    pub stems_x: &'static [Stem],
    /// The same for horizontal lines and the top and bottom of curves.
    pub stems_y: &'static [Stem],
}

/// A place in a drawing that has to land on whole pixels to look sharp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stem {
    /// Where on the grid.
    pub at: f32,
    /// How wide the thing here is besides its line: nothing for a straight
    /// line or the outermost point of a curve, the size of a dot. A dot is
    /// moved as a whole, so that it stays round.
    pub across: f32,
}

// Short names keep the generated file small.

const fn stem(at: f32) -> Stem {
    Stem { at, across: 0.0 }
}

const fn dot(at: f32, across: f32) -> Stem {
    Stem { at, across }
}

const fn line(x: f32, y: f32) -> Step {
    Step::Line(Point::new(x, y))
}

const fn curve(x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) -> Step {
    Step::Curve(Point::new(x1, y1), Point::new(x2, y2), Point::new(x, y))
}

const fn open(x: f32, y: f32, steps: &'static [Step]) -> Subpath<'static> {
    Subpath {
        start: Point::new(x, y),
        steps,
        closed: false,
    }
}

const fn closed(x: f32, y: f32, steps: &'static [Step]) -> Subpath<'static> {
    Subpath {
        start: Point::new(x, y),
        steps,
        closed: true,
    }
}

// A coordinate may happen to read like a rounded mathematical constant.
#[allow(clippy::approx_constant)]
mod generated {
    use super::{Glyph, Point, closed, curve, dot, line, open, stem};

    include!(concat!(env!("OUT_DIR"), "/icons.rs"));
}

pub use generated::Icon;
