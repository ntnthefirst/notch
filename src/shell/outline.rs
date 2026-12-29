//! The outline of the shell as path steps. Pure geometry, no Windows calls.
//!
//! The shell hangs from the top edge of the screen. Its body is a rectangle
//! whose top side lies on that edge. Two concave shoulders join the body to
//! the edge, and the two lower corners are convex. Every curve is a smoothed
//! corner: it reaches further along the edges than a circular arc would, so
//! the curvature eases in instead of starting abruptly.

use crate::geometry::{Direction, Point};
use crate::theme;

/// Distance from each edge at which a circular arc of radius 1 crosses the
/// diagonal of its corner: `1 - 1/sqrt(2)`.
const ARC_INSET: f32 = 0.292_893_2;

/// Where the shell is and how large, in DIPs. The top is always `y = 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellGeometry {
    /// X of the left side of the body.
    pub left: f32,
    /// Width of the body, without the shoulders.
    pub width: f32,
    pub height: f32,
    /// Radius of the concave shoulders.
    pub shoulder: f32,
    /// Radius of the two lower corners.
    pub corner: f32,
}

impl ShellGeometry {
    /// The small notch, with its body starting at `left`.
    pub const fn small(left: f32) -> Self {
        Self {
            left,
            width: theme::shell::SMALL_WIDTH,
            height: theme::shell::SMALL_HEIGHT,
            shoulder: theme::shell::SHOULDER,
            corner: theme::shell::SMALL_CORNER,
        }
    }

    /// The open panel, with its body starting at `left`.
    pub const fn open(left: f32) -> Self {
        Self {
            left,
            width: theme::shell::OPEN_WIDTH,
            height: theme::shell::OPEN_HEIGHT,
            shoulder: theme::shell::SHOULDER,
            corner: theme::shell::OPEN_CORNER,
        }
    }

    /// How far each shoulder sticks out past the body along the top edge.
    pub fn shoulder_reach(&self) -> f32 {
        let wanted = self.shoulder.max(0.0) * theme::shell::CORNER_REACH;
        wanted.min(self.height.max(0.0) / 2.0)
    }

    /// How far each lower corner reaches along its two edges.
    pub fn corner_reach(&self) -> f32 {
        let wanted = self.corner.max(0.0) * theme::shell::CORNER_REACH;
        let below_shoulder = (self.height - self.shoulder_reach()).max(0.0);
        wanted.min(self.width.max(0.0) / 2.0).min(below_shoulder)
    }
}

/// One step of a closed path.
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

/// A closed path. It starts at `start`, follows `steps`, and closes with a
/// straight line back to `start` along the top edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub start: Point,
    pub steps: [Step; 7],
}

/// The outline of a shell with the given geometry.
pub fn outline(geometry: &ShellGeometry) -> Outline {
    let left = geometry.left;
    let right = left + geometry.width.max(0.0);
    let bottom = geometry.height.max(0.0);
    let shoulder = geometry.shoulder_reach();
    let corner = geometry.corner_reach();

    let top_left = Point::new(left, 0.0);
    let bottom_left = Point::new(left, bottom);
    let bottom_right = Point::new(right, bottom);
    let top_right = Point::new(right, 0.0);

    Outline {
        start: top_left.along(Direction::Left, shoulder),
        steps: [
            smooth_corner(top_left, Direction::Left, Direction::Down, shoulder),
            Step::Line(bottom_left.along(Direction::Up, corner)),
            smooth_corner(bottom_left, Direction::Up, Direction::Right, corner),
            Step::Line(bottom_right.along(Direction::Left, corner)),
            smooth_corner(bottom_right, Direction::Left, Direction::Up, corner),
            Step::Line(top_right.along(Direction::Down, shoulder)),
            smooth_corner(top_right, Direction::Down, Direction::Right, shoulder),
        ],
    }
}

/// The curve that rounds `corner`. It arrives from the point `reach` away in
/// direction `from`, and ends at the point `reach` away in direction `to`.
fn smooth_corner(corner: Point, from: Direction, to: Direction, reach: f32) -> Step {
    let handle = reach * handle_ratio(theme::shell::CORNER_REACH);
    Step::Curve(
        corner.along(from, handle),
        corner.along(to, handle),
        corner.along(to, reach),
    )
}

/// How far the control points sit from the corner, as a share of the reach.
///
/// Chosen so the curve crosses the diagonal of the corner at the same point
/// as a circular arc of the nominal radius. That keeps the apparent radius
/// the same whatever the reach. With a reach of 1 this is the usual
/// circular-arc approximation.
fn handle_ratio(reach: f32) -> f32 {
    ((8.0 * ARC_INSET / reach - 1.0) / 3.0).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(outline: &Outline) -> Vec<Point> {
        let mut all = vec![outline.start];
        for step in &outline.steps {
            match *step {
                Step::Line(end) => all.push(end),
                Step::Curve(first, second, end) => all.extend([first, second, end]),
            }
        }
        all
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_reach_of_one_gives_the_circular_arc_handles() {
        // 0.5523 is the standard control distance for a quarter circle,
        // measured from the curve end; ours is measured from the corner.
        assert!(close(handle_ratio(1.0), 1.0 - 0.552_284_8));
    }

    #[test]
    fn starts_and_ends_on_the_top_edge() {
        let shape = outline(&ShellGeometry::small(100.0));
        let reach = ShellGeometry::small(100.0).shoulder_reach();
        assert_eq!(shape.start, Point::new(100.0 - reach, 0.0));
        let end = shape.steps[6].end();
        assert!(close(end.x, 100.0 + theme::shell::SMALL_WIDTH + reach));
        assert!(close(end.y, 0.0));
    }

    #[test]
    fn is_mirrored_around_its_centre() {
        let geometry = ShellGeometry::open(40.0);
        let centre = geometry.left + geometry.width / 2.0;
        let all = points(&outline(&geometry));
        let mirrored: Vec<Point> = all.iter().rev().copied().collect();
        for (a, b) in all.iter().zip(&mirrored) {
            assert!(close(a.x - centre, centre - b.x), "{a:?} against {b:?}");
            assert!(close(a.y, b.y), "{a:?} against {b:?}");
        }
    }

    #[test]
    fn stays_inside_its_bounds() {
        let geometry = ShellGeometry::small(20.0);
        let reach = geometry.shoulder_reach();
        for point in points(&outline(&geometry)) {
            assert!(point.x >= geometry.left - reach - 1e-4);
            assert!(point.x <= geometry.left + geometry.width + reach + 1e-4);
            assert!((0.0..=geometry.height + 1e-4).contains(&point.y));
        }
    }

    #[test]
    fn curves_shrink_to_fit_a_tiny_shell() {
        let geometry = ShellGeometry {
            left: 0.0,
            width: 10.0,
            height: 6.0,
            shoulder: 8.0,
            corner: 28.0,
        };
        assert!(close(geometry.shoulder_reach(), 3.0));
        assert!(close(geometry.corner_reach(), 3.0));
    }

    #[test]
    fn a_collapsed_shell_has_no_area_and_no_invalid_numbers() {
        let geometry = ShellGeometry {
            height: 0.0,
            ..ShellGeometry::small(0.0)
        };
        for point in points(&outline(&geometry)) {
            assert!(point.x.is_finite());
            assert_eq!(point.y, 0.0);
        }
    }

    #[test]
    fn negative_sizes_are_treated_as_empty() {
        let geometry = ShellGeometry {
            left: 5.0,
            width: -10.0,
            height: -3.0,
            shoulder: -1.0,
            corner: -1.0,
        };
        for point in points(&outline(&geometry)) {
            assert_eq!(point, Point::new(5.0, 0.0));
        }
    }
}
