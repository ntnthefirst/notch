//! Measures a glyph: the box it fills, and the size and the middle of its
//! outline.
//!
//! The outline is what a band stretched around the shape would enclose.
//! The eye judges how large a glyph is, and where its middle lies, by that
//! outline more than by its box: a disc looks smaller than a square of the
//! same width. The app uses the measures to draw glyphs of different build
//! at the same apparent size, see `src/appicons/glyph.rs`.

use super::path::Outline;
use crate::geometry::{Point, Step};

/// Straight pieces a curve is cut into. The marks are drawn about 24 units
/// large, so the pieces are far shorter than anything the measures notice.
const PIECES: u16 = 24;

/// What was measured, in the units of the glyph file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// The area inside the outline.
    pub area: f32,
    /// The middle of the outline: the point it would balance on.
    pub centre: Point,
}

/// Measures the shape that `outlines` make together. `None` when they
/// enclose nothing.
pub fn measure(outlines: &[Outline]) -> Option<Measure> {
    let points: Vec<Point> = outlines.iter().flat_map(points).collect();
    let left = points.iter().map(|point| point.x).reduce(f32::min)?;
    let right = points.iter().map(|point| point.x).reduce(f32::max)?;
    let top = points.iter().map(|point| point.y).reduce(f32::min)?;
    let bottom = points.iter().map(|point| point.y).reduce(f32::max)?;
    let (area, centre) = balance(&band(points))?;
    Some(Measure {
        left,
        top,
        right,
        bottom,
        area,
        centre,
    })
}

/// The points of an outline, with every curve cut into straight pieces.
fn points(outline: &Outline) -> Vec<Point> {
    let mut points = vec![outline.start];
    let mut at = outline.start;
    for step in &outline.steps {
        match *step {
            Step::Line(end) => points.push(end),
            Step::Curve(first, second, end) => {
                for piece in 1..=PIECES {
                    let t = f32::from(piece) / f32::from(PIECES);
                    points.push(on_curve([at, first, second, end], t));
                }
            }
        }
        at = step.end();
    }
    points
}

/// The point at `t`, from 0 to 1, along a cubic curve.
fn on_curve([p0, p1, p2, p3]: [Point; 4], t: f32) -> Point {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    Point::new(
        a * p0.x + b * p1.x + c * p2.x + d * p3.x,
        a * p0.y + b * p1.y + c * p2.y + d * p3.y,
    )
}

/// Twice the area of the triangle `a`, `b`, `c`. Its sign says which way
/// the three points turn.
fn turn(a: Point, b: Point, c: Point) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// The corners of the band stretched around `points`, in order around it
/// (Andrew's monotone chain).
fn band(mut points: Vec<Point>) -> Vec<Point> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    let mut hull: Vec<Point> = Vec::new();
    let passes: [&mut dyn Iterator<Item = &Point>; 2] =
        [&mut points.iter(), &mut points.iter().rev()];
    for pass in passes {
        // The corners of the pass before stay as they are.
        let kept = hull.len() + 1;
        for &point in pass {
            while hull.len() > kept
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0
            {
                hull.pop();
            }
            hull.push(point);
        }
        // The last point of a pass is the first of the next one.
        hull.pop();
    }
    hull
}

/// The area of a polygon and the point it balances on. `None` for a
/// polygon without area.
fn balance(corners: &[Point]) -> Option<(f32, Point)> {
    let first = *corners.first()?;
    let (mut doubled, mut x, mut y) = (0.0, 0.0, 0.0);
    for pair in corners.windows(2) {
        // The polygon as a fan of triangles from its first corner.
        let part = turn(first, pair[0], pair[1]);
        doubled += part;
        x += part * (first.x + pair[0].x + pair[1].x) / 3.0;
        y += part * (first.y + pair[0].y + pair[1].y) / 3.0;
    }
    let area: f32 = doubled / 2.0;
    (area.abs() > 0.0).then(|| (area.abs(), Point::new(x / doubled, y / doubled)))
}

#[cfg(test)]
mod tests {
    use super::super::path::parse;
    use super::*;

    fn measured(d: &str) -> Measure {
        measure(&parse(d).unwrap()).unwrap()
    }

    fn close(a: f32, b: f32, slack: f32) -> bool {
        (a - b).abs() < slack
    }

    #[test]
    fn a_rectangle_has_its_own_box_area_and_middle() {
        let found = measured("M2 3h8v4h-8z");
        assert_eq!(
            (found.left, found.top, found.right, found.bottom),
            (2.0, 3.0, 10.0, 7.0)
        );
        assert!(close(found.area, 32.0, 0.001), "{}", found.area);
        assert!(close(found.centre.x, 6.0, 0.001) && close(found.centre.y, 5.0, 0.001));
    }

    #[test]
    fn a_circle_has_the_area_of_a_circle() {
        let found = measured("M0 12a12 12 0 1024 0 12 12 0 10-24 0z");
        let expected = std::f32::consts::PI * 144.0;
        assert!(close(found.area, expected, 0.5), "{}", found.area);
        assert!(close(found.right, 24.0, 0.01) && close(found.left, 0.0, 0.01));
        assert!(close(found.bottom, 24.0, 0.01) && close(found.top, 0.0, 0.01));
        assert!(close(found.centre.x, 12.0, 0.01) && close(found.centre.y, 12.0, 0.01));
    }

    #[test]
    fn holes_and_dents_do_not_change_the_outline() {
        let solid = measured("M0 0h10v10h-10z");
        let with_hole = measured("M0 0h10v10h-10z M2 2v6h6v-6z");
        // A notch cut into the right side.
        let dented = measured("M0 0h10v4h-6v2h6v4h-10z");
        for found in [with_hole, dented] {
            assert!(close(found.area, solid.area, 0.001), "{}", found.area);
            assert_eq!(found.centre, solid.centre);
        }
    }

    #[test]
    fn parts_that_lie_apart_are_measured_as_one() {
        let found = measured("M0 0h2v2h-2z M8 8h2v2h-2z");
        // The band runs around both squares: a hexagon.
        assert!(close(found.area, 36.0, 0.001), "{}", found.area);
        assert!(close(found.centre.x, 5.0, 0.001) && close(found.centre.y, 5.0, 0.001));
    }

    #[test]
    fn the_middle_lies_where_the_weight_is() {
        // A triangle that points to the right: most of it is on the left.
        let found = measured("M0 0L12 6L0 12z");
        assert!(close(found.area, 72.0, 0.001));
        assert!(close(found.centre.x, 4.0, 0.001) && close(found.centre.y, 6.0, 0.001));
    }

    #[test]
    fn the_direction_of_a_path_makes_no_difference() {
        assert_eq!(measured("M0 0h10v10h-10z"), measured("M0 0v10h10v-10z"));
    }

    #[test]
    fn what_encloses_nothing_has_no_measure() {
        assert_eq!(measure(&parse("M0 0h10").unwrap()), None);
        assert_eq!(measure(&parse("M3 3h0v0z").unwrap()), None);
        assert_eq!(measure(&[]), None);
    }
}
