//! Plain geometry in device-independent pixels (1 DIP = 1/96 inch).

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn along_moves_in_screen_space() {
        let origin = Point::new(10.0, 10.0);
        assert_eq!(origin.along(Direction::Down, 4.0), Point::new(10.0, 14.0));
        assert_eq!(origin.along(Direction::Up, 4.0), Point::new(10.0, 6.0));
        assert_eq!(origin.along(Direction::Left, 4.0), Point::new(6.0, 10.0));
        assert_eq!(origin.along(Direction::Right, 4.0), Point::new(14.0, 10.0));
    }
}
