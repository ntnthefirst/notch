//! Points and path steps, in the form build steps write into the app.
//!
//! These have the shape of `Point` and `Step` in `src/geometry.rs` and
//! hold no more of that module. A build script cannot take the file
//! itself: the files that module is split into are only found from the
//! app's own folder. `tests/appicons.rs` compiles the build step against
//! the app's types, so a difference between the two does not go unseen.

/// A position, measured from the top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// One step of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Line(Point),
    /// A cubic Bezier curve: two control points, then the end point.
    Curve(Point, Point, Point),
}

impl Step {
    pub fn end(&self) -> Point {
        match *self {
            Self::Line(end) | Self::Curve(_, _, end) => end,
        }
    }
}
