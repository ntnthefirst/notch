//! Elliptical arcs of SVG path data as cubic Bezier curves, which is all the
//! renderer draws. Pure arithmetic, following the conversion in the SVG
//! specification (implementation notes, "Conversion from endpoint to center
//! parameterization").

use std::f64::consts::{FRAC_PI_2, TAU};

use crate::geometry::{Point, Step};

/// Far above the error of the arithmetic here, far below any angle that
/// shows.
const ROUNDING: f64 = 1e-9;

/// An arc as path data gives it: from the current point to `to`, along an
/// ellipse with the radii `rx` and `ry` that is turned by `rotation` degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub from: Point,
    pub rx: f32,
    pub ry: f32,
    pub rotation: f32,
    /// Take the longer of the two possible ways round.
    pub large: bool,
    /// Turn clockwise on screen.
    pub sweep: bool,
    pub to: Point,
}

/// The ellipse an arc lies on, and the part of it the arc covers.
struct Centred {
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    cos: f64,
    sin: f64,
    start: f64,
    /// Signed angle from the start to the end of the arc.
    sweep: f64,
}

impl Centred {
    fn point(&self, angle: f64) -> (f64, f64) {
        let (x, y) = (self.rx * angle.cos(), self.ry * angle.sin());
        (
            self.cx + self.cos * x - self.sin * y,
            self.cy + self.sin * x + self.cos * y,
        )
    }

    /// The direction of travel at `angle`, scaled by `length`.
    fn tangent(&self, angle: f64, length: f64) -> (f64, f64) {
        let (x, y) = (-self.rx * angle.sin(), self.ry * angle.cos());
        (
            length * (self.cos * x - self.sin * y),
            length * (self.sin * x + self.cos * y),
        )
    }
}

/// The curves that draw `arc`. An arc without radii is a straight line, and
/// an arc that ends where it starts draws nothing: both as SVG defines it.
pub fn arc_steps(arc: &Arc) -> Vec<Step> {
    if arc.from == arc.to {
        return Vec::new();
    }
    let Some(centred) = centre(arc) else {
        return vec![Step::Line(arc.to)];
    };
    // A cubic curve follows a quarter turn closely, and no more than that.
    // The margin keeps rounding from splitting an exact quarter in two.
    let pieces = (centred.sweep.abs() / FRAC_PI_2 - ROUNDING).ceil().max(1.0);
    let turn = centred.sweep / pieces;
    let handle = 4.0 / 3.0 * (turn / 4.0).tan();
    let count = pieces as usize;
    (0..count)
        .map(|piece| {
            let from = centred.start + turn * piece as f64;
            let to = from + turn;
            let (x1, y1) = centred.point(from);
            let (dx1, dy1) = centred.tangent(from, handle);
            let (x2, y2) = centred.point(to);
            let (dx2, dy2) = centred.tangent(to, handle);
            // The last piece ends exactly where the path data says, so
            // rounding never opens a gap to the next command.
            let end = if piece + 1 == count {
                arc.to
            } else {
                point(x2, y2)
            };
            Step::Curve(point(x1 + dx1, y1 + dy1), point(x2 - dx2, y2 - dy2), end)
        })
        .collect()
}

fn point(x: f64, y: f64) -> Point {
    Point::new(x as f32, y as f32)
}

/// Finds the centre and the angles of an arc, or `None` when it has no
/// radius to turn around.
fn centre(arc: &Arc) -> Option<Centred> {
    let (mut rx, mut ry) = (f64::from(arc.rx).abs(), f64::from(arc.ry).abs());
    if rx == 0.0 || ry == 0.0 {
        return None;
    }
    let (sin, cos) = f64::from(arc.rotation).to_radians().sin_cos();
    let half_dx = (f64::from(arc.from.x) - f64::from(arc.to.x)) / 2.0;
    let half_dy = (f64::from(arc.from.y) - f64::from(arc.to.y)) / 2.0;
    // The start point, seen from the middle of the chord, on the axes of
    // the ellipse.
    let x1 = cos * half_dx + sin * half_dy;
    let y1 = -sin * half_dx + cos * half_dy;

    // Radii too small to reach from start to end grow until they just do.
    let reach = (x1 / rx).powi(2) + (y1 / ry).powi(2);
    if reach > 1.0 {
        rx *= reach.sqrt();
        ry *= reach.sqrt();
    }

    let numerator = (rx * ry).powi(2) - (rx * y1).powi(2) - (ry * x1).powi(2);
    let denominator = (rx * y1).powi(2) + (ry * x1).powi(2);
    let mut factor = (numerator.max(0.0) / denominator).sqrt();
    if arc.large == arc.sweep {
        factor = -factor;
    }
    let cxp = factor * rx * y1 / ry;
    let cyp = -factor * ry * x1 / rx;

    let start = ((y1 - cyp) / ry).atan2((x1 - cxp) / rx);
    let end = ((-y1 - cyp) / ry).atan2((-x1 - cxp) / rx);
    let mut sweep = end - start;
    if arc.sweep && sweep < 0.0 {
        sweep += TAU;
    } else if !arc.sweep && sweep > 0.0 {
        sweep -= TAU;
    }

    let mid_x = (f64::from(arc.from.x) + f64::from(arc.to.x)) / 2.0;
    let mid_y = (f64::from(arc.from.y) + f64::from(arc.to.y)) / 2.0;
    Some(Centred {
        cx: cos * cxp - sin * cyp + mid_x,
        cy: sin * cxp + cos * cyp + mid_y,
        rx,
        ry,
        cos,
        sin,
        start,
        sweep,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(from: (f32, f32), r: f32, large: bool, sweep: bool, to: (f32, f32)) -> Arc {
        Arc {
            from: Point::new(from.0, from.1),
            rx: r,
            ry: r,
            rotation: 0.0,
            large,
            sweep,
            to: Point::new(to.0, to.1),
        }
    }

    /// The point halfway along a curve.
    fn middle(from: Point, step: &Step) -> Point {
        let Step::Curve(first, second, end) = *step else {
            panic!("not a curve");
        };
        Point::new(
            (from.x + 3.0 * first.x + 3.0 * second.x + end.x) / 8.0,
            (from.y + 3.0 * first.y + 3.0 * second.y + end.y) / 8.0,
        )
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn a_quarter_circle_is_one_curve_through_the_circle() {
        // Clockwise on screen from the top of a circle around (0, 0) to its
        // right side.
        let quarter = arc((0.0, -10.0), 10.0, false, true, (10.0, 0.0));
        let steps = arc_steps(&quarter);
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].end(), quarter.to);
        let mid = middle(quarter.from, &steps[0]);
        let on_circle = 10.0 / 2.0_f32.sqrt();
        assert!(
            close(mid.x, on_circle) && close(mid.y, -on_circle),
            "{mid:?}"
        );
    }

    #[test]
    fn the_sweep_flag_picks_the_side_of_the_chord() {
        let clockwise = arc((0.0, -10.0), 10.0, false, true, (10.0, 0.0));
        let counter = arc((0.0, -10.0), 10.0, false, false, (10.0, 0.0));
        let inside = middle(clockwise.from, &arc_steps(&clockwise)[0]);
        let outside = middle(counter.from, &arc_steps(&counter)[0]);
        // The other way round turns about (10, -10) and bulges towards it.
        assert!(inside.x > 5.0 && inside.y < -5.0);
        assert!(outside.x < 5.0 && outside.y > -5.0);
    }

    #[test]
    fn the_large_flag_takes_the_long_way_round() {
        let long = arc((0.0, -10.0), 10.0, true, true, (10.0, 0.0));
        let steps = arc_steps(&long);
        // Three quarters of a turn, in pieces of a quarter at most.
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[2].end(), long.to);
        // It passes the far side of the circle it turns around, at (10, -10).
        let first_end = steps[0].end();
        assert!(
            close(first_end.x, 10.0) && close(first_end.y, -20.0),
            "{first_end:?}"
        );
    }

    #[test]
    fn a_half_circle_is_two_curves_through_the_far_point() {
        let half = arc((0.0, 0.0), 5.0, false, true, (10.0, 0.0));
        let steps = arc_steps(&half);
        assert_eq!(steps.len(), 2);
        let top = steps[0].end();
        assert!(close(top.x, 5.0) && close(top.y, -5.0), "{top:?}");
    }

    #[test]
    fn radii_that_are_too_small_grow_to_reach_the_end() {
        let stretched = arc((0.0, 0.0), 1.0, false, true, (10.0, 0.0));
        let top = arc_steps(&stretched)[0].end();
        assert!(close(top.x, 5.0) && close(top.y, -5.0), "{top:?}");
    }

    #[test]
    fn an_ellipse_keeps_its_two_radii() {
        let wide = Arc {
            rx: 10.0,
            ry: 4.0,
            ..arc((-10.0, 0.0), 0.0, false, true, (10.0, 0.0))
        };
        let top = arc_steps(&wide)[0].end();
        assert!(close(top.x, 0.0) && close(top.y, -4.0), "{top:?}");
    }

    #[test]
    fn arcs_without_a_radius_or_a_length_degenerate() {
        let flat = arc((0.0, 0.0), 0.0, false, true, (4.0, 0.0));
        assert_eq!(arc_steps(&flat), [Step::Line(Point::new(4.0, 0.0))]);
        let nowhere = arc((1.0, 1.0), 5.0, false, true, (1.0, 1.0));
        assert!(arc_steps(&nowhere).is_empty());
    }
}
