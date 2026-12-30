//! Plain geometry in device-independent pixels (1 DIP = 1/96 inch).

mod rect;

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

    /// The point `distance` away from this one along `direction`.
    pub fn along(self, direction: Direction, distance: f32) -> Self {
        let (dx, dy) = direction.unit();
        Self::new(self.x + dx * distance, self.y + dy * distance)
    }
}

/// A width and a height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// A rectangle with sides along the axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// The top-left corner.
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub fn center(&self) -> Point {
        Point::new(
            self.origin.x + self.size.width / 2.0,
            self.origin.y + self.size.height / 2.0,
        )
    }
}

/// One of the four axis directions. Y grows downwards, as on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    const fn unit(self) -> (f32, f32) {
        match self {
            Self::Left => (-1.0, 0.0),
            Self::Right => (1.0, 0.0),
            Self::Up => (0.0, -1.0),
            Self::Down => (0.0, 1.0),
        }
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

/// One uninterrupted line of a path: it starts at `start` and follows
/// `steps`. A path can have several.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Subpath<'a> {
    pub start: Point,
    pub steps: &'a [Step],
    /// Whether a straight line joins the end back to the start.
    pub closed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_centre_of_a_rectangle_is_halfway_its_sides() {
        let rect = Rect::new(10.0, 20.0, 8.0, 4.0);
        assert_eq!(rect.center(), Point::new(14.0, 22.0));
    }

    #[test]
    fn along_moves_in_screen_space() {
        let origin = Point::new(10.0, 10.0);
        assert_eq!(origin.along(Direction::Down, 4.0), Point::new(10.0, 14.0));
        assert_eq!(origin.along(Direction::Up, 4.0), Point::new(10.0, 6.0));
        assert_eq!(origin.along(Direction::Left, 4.0), Point::new(6.0, 10.0));
        assert_eq!(origin.along(Direction::Right, 4.0), Point::new(14.0, 10.0));
    }
}
