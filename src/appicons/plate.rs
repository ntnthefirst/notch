//! The outline of a tile: a square with round corners. Pure geometry.

use crate::geometry::{Point, Step};
use crate::theme::appicons::CORNER_SHARE;

/// How far the control points of a quarter circle lie from its ends, as a
/// share of the radius, for a curve that follows the circle closely.
const ARC_HANDLE: f32 = 0.552_284_8;

/// A closed path. It starts at `start` and follows `steps`, the last of
/// which ends where it started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub start: Point,
    pub steps: [Step; 8],
}

/// The outline of a tile with this side whose top left corner is at
/// `corner`.
pub fn outline(corner: Point, side: f32) -> Outline {
    let side = side.max(0.0);
    let radius = side * CORNER_SHARE.clamp(0.0, 0.5);
    // How far a control point lies from the corner of the square.
    let pull = radius * (1.0 - ARC_HANDLE);
    let (left, top) = (corner.x, corner.y);
    let (right, bottom) = (left + side, top + side);
    let at = Point::new;
    Outline {
        start: at(left + radius, top),
        steps: [
            Step::Line(at(right - radius, top)),
            Step::Curve(
                at(right - pull, top),
                at(right, top + pull),
                at(right, top + radius),
            ),
            Step::Line(at(right, bottom - radius)),
            Step::Curve(
                at(right, bottom - pull),
                at(right - pull, bottom),
                at(right - radius, bottom),
            ),
            Step::Line(at(left + radius, bottom)),
            Step::Curve(
                at(left + pull, bottom),
                at(left, bottom - pull),
                at(left, bottom - radius),
            ),
            Step::Line(at(left, top + radius)),
            Step::Curve(
                at(left, top + pull),
                at(left + pull, top),
                at(left + radius, top),
            ),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ends(outline: &Outline) -> Vec<Point> {
        outline.steps.iter().map(Step::end).collect()
    }

    #[test]
    fn the_outline_runs_around_the_square_and_ends_where_it_starts() {
        let outline = outline(Point::new(10.0, 20.0), 100.0);
        let radius = 100.0 * CORNER_SHARE;
        assert_eq!(outline.start, Point::new(10.0 + radius, 20.0));
        assert_eq!(
            ends(&outline),
            [
                Point::new(110.0 - radius, 20.0),
                Point::new(110.0, 20.0 + radius),
                Point::new(110.0, 120.0 - radius),
                Point::new(110.0 - radius, 120.0),
                Point::new(10.0 + radius, 120.0),
                Point::new(10.0, 120.0 - radius),
                Point::new(10.0, 20.0 + radius),
                outline.start,
            ]
        );
    }

    #[test]
    fn nothing_reaches_outside_the_square() {
        let outline = outline(Point::new(3.0, 4.0), 20.0);
        for step in outline.steps {
            let points = match step {
                Step::Line(end) => vec![end],
                Step::Curve(first, second, end) => vec![first, second, end],
            };
            for point in points {
                assert!((3.0..=23.0).contains(&point.x), "{point:?}");
                assert!((4.0..=24.0).contains(&point.y), "{point:?}");
            }
        }
    }

    #[test]
    fn a_corner_follows_a_circle() {
        let outline = outline(Point::new(0.0, 0.0), 100.0);
        let radius = 100.0 * CORNER_SHARE;
        // The middle of the curve at the top right, against the circle
        // around the centre of that corner.
        let Step::Curve(first, second, end) = outline.steps[1] else {
            panic!("the second step is a corner");
        };
        let start = outline.steps[0].end();
        let middle = Point::new(
            (start.x + 3.0 * first.x + 3.0 * second.x + end.x) / 8.0,
            (start.y + 3.0 * first.y + 3.0 * second.y + end.y) / 8.0,
        );
        let centre = Point::new(100.0 - radius, radius);
        let distance = ((middle.x - centre.x).powi(2) + (middle.y - centre.y).powi(2)).sqrt();
        assert!((distance - radius).abs() < radius * 0.001);
    }

    #[test]
    fn a_side_of_nothing_gives_a_point() {
        let outline = outline(Point::new(5.0, 6.0), -3.0);
        assert!(
            ends(&outline)
                .iter()
                .all(|end| *end == Point::new(5.0, 6.0))
        );
    }
}
