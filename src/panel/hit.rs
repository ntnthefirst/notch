//! Whether a point is on the shell. The window is larger than the shell,
//! and everything around the shell has to behave as if no window is there.

use crate::geometry::{Point, Step};
use crate::shell::{ShellGeometry, outline};

/// Straight pieces each curve is cut into. The curves are a few DIPs long,
/// so this is far finer than a pixel.
const PIECES: usize = 8;

/// Whether `point` lies on the shell with this geometry.
pub fn on_shell(geometry: &ShellGeometry, point: Point) -> bool {
    let reach = geometry.shoulder_reach();
    let outside_box = point.y < 0.0
        || point.y >= geometry.height
        || point.x < geometry.left - reach
        || point.x >= geometry.left + geometry.width + reach;
    if outside_box || geometry.width <= 0.0 {
        return false;
    }
    let shape = outline(geometry);
    let mut inside = false;
    let mut from = shape.start;
    for step in &shape.steps {
        match *step {
            Step::Line(to) => inside ^= crosses(from, to, point),
            Step::Curve(first, second, to) => {
                let mut previous = from;
                for piece in 1..=PIECES {
                    let next = along_curve(from, first, second, to, piece as f32 / PIECES as f32);
                    inside ^= crosses(previous, next, point);
                    previous = next;
                }
            }
        }
        from = step.end();
    }
    inside ^ crosses(from, shape.start, point)
}

/// Whether a ray from `point` to the right crosses the line from `a` to `b`.
/// A point is inside a closed shape when such a ray crosses its outline an
/// odd number of times.
fn crosses(a: Point, b: Point, point: Point) -> bool {
    if (a.y > point.y) == (b.y > point.y) {
        return false;
    }
    let at = a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x);
    point.x < at
}

/// The point at `t` (from 0 to 1) on a cubic Bezier curve.
fn along_curve(start: Point, first: Point, second: Point, end: Point, t: f32) -> Point {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    Point::new(
        a * start.x + b * first.x + c * second.x + d * end.x,
        a * start.y + b * first.y + c * second.y + d * end.y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> ShellGeometry {
        ShellGeometry::small(100.0)
    }

    #[test]
    fn the_body_is_on_the_shell() {
        let shell = small();
        assert!(on_shell(&shell, Point::new(204.0, 16.0)));
        assert!(on_shell(&shell, Point::new(100.5, 16.0)));
        assert!(on_shell(&shell, Point::new(307.5, 16.0)));
        assert!(on_shell(&shell, Point::new(204.0, 0.5)));
        assert!(on_shell(&shell, Point::new(204.0, 31.5)));
    }

    #[test]
    fn what_lies_around_it_is_not() {
        let shell = small();
        assert!(!on_shell(&shell, Point::new(204.0, 32.5)));
        assert!(!on_shell(&shell, Point::new(204.0, -0.5)));
        assert!(!on_shell(&shell, Point::new(80.0, 16.0)));
        assert!(!on_shell(&shell, Point::new(330.0, 16.0)));
    }

    #[test]
    fn the_shoulders_flare_out_along_the_top_only() {
        let shell = small();
        // Just left of the body: on the shell right under the edge of the
        // screen, off it further down where the shoulder has curved away.
        assert!(on_shell(&shell, Point::new(99.0, 0.25)));
        assert!(!on_shell(&shell, Point::new(99.0, 11.0)));
        assert!(on_shell(&shell, Point::new(309.0, 0.25)));
        assert!(!on_shell(&shell, Point::new(309.0, 11.0)));
        // The far tip of a shoulder is thinner than a pixel.
        assert!(!on_shell(&shell, Point::new(89.0, 2.0)));
    }

    #[test]
    fn the_lower_corners_are_rounded_off() {
        let shell = small();
        assert!(!on_shell(&shell, Point::new(100.5, 31.5)));
        assert!(!on_shell(&shell, Point::new(307.5, 31.5)));
        assert!(on_shell(&shell, Point::new(106.0, 26.0)));
        assert!(on_shell(&shell, Point::new(302.0, 26.0)));
    }

    #[test]
    fn a_shell_that_is_tucked_away_is_nowhere() {
        let mut shell = small();
        shell.height = 0.0;
        assert!(!on_shell(&shell, Point::new(204.0, 0.0)));
        shell.height = 32.0;
        shell.width = 0.0;
        assert!(!on_shell(&shell, Point::new(100.0, 16.0)));
    }

    #[test]
    fn the_open_panel_is_one_large_shape() {
        let shell = ShellGeometry::open(40.0);
        assert!(on_shell(&shell, Point::new(400.0, 104.0)));
        assert!(on_shell(&shell, Point::new(41.0, 104.0)));
        assert!(on_shell(&shell, Point::new(759.0, 180.0)));
        assert!(!on_shell(&shell, Point::new(41.0, 207.0)));
        assert!(!on_shell(&shell, Point::new(30.0, 104.0)));
    }
}
