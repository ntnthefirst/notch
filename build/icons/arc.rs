//! Elliptical arcs as cubic curves, since that is all the app draws.

use std::f64::consts::{FRAC_PI_2, TAU};

use super::figure::{Pt, Seg, TINY};

/// An arc as SVG path data describes it: from the current point to `to`,
/// along an ellipse with the given radii, turned by `rotation` degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub radius_x: f64,
    pub radius_y: f64,
    pub rotation: f64,
    /// Take the long way round the ellipse.
    pub large: bool,
    /// Go clockwise on screen.
    pub sweep: bool,
    pub to: Pt,
}

/// The ellipse an arc runs along, and the part of it that is used.
struct Ellipse {
    centre: Pt,
    radius_x: f64,
    radius_y: f64,
    cos: f64,
    sin: f64,
    /// Angle on the ellipse where the arc starts.
    start: f64,
    /// Angle the arc covers, negative when it runs anticlockwise.
    extent: f64,
}

impl Ellipse {
    fn point(&self, angle: f64) -> Pt {
        let (x, y) = (self.radius_x * angle.cos(), self.radius_y * angle.sin());
        Pt::new(
            self.centre.x + x * self.cos - y * self.sin,
            self.centre.y + x * self.sin + y * self.cos,
        )
    }

    /// The direction of travel at `angle`, scaled like the angle itself.
    fn tangent(&self, angle: f64) -> Pt {
        let (x, y) = (-self.radius_x * angle.sin(), self.radius_y * angle.cos());
        Pt::new(x * self.cos - y * self.sin, x * self.sin + y * self.cos)
    }
}

/// The curves that draw `arc` starting at `from`: none when it goes
/// nowhere, a straight line when a radius is zero, as SVG prescribes.
pub fn to_curves(from: Pt, arc: &Arc) -> Vec<Seg> {
    if from.distance(arc.to) < TINY {
        return Vec::new();
    }
    if arc.radius_x.abs() < TINY || arc.radius_y.abs() < TINY {
        return vec![Seg::Line(arc.to)];
    }
    let ellipse = locate(from, arc);
    // A quarter turn per curve keeps the error far below what shows.
    let pieces = (ellipse.extent.abs() / FRAC_PI_2 - 1e-9).ceil().max(1.0) as usize;
    let step = ellipse.extent / pieces as f64;
    let reach = 4.0 / 3.0 * (step / 4.0).tan();
    let mut curves = Vec::with_capacity(pieces);
    let mut start = from;
    for piece in 0..pieces {
        let begin = ellipse.start + step * piece as f64;
        let end = begin + step;
        // The last curve ends exactly where the source says, not where
        // rounding puts it.
        let stop = if piece + 1 == pieces {
            arc.to
        } else {
            ellipse.point(end)
        };
        let (leave, arrive) = (ellipse.tangent(begin), ellipse.tangent(end));
        curves.push(Seg::Curve(
            Pt::new(start.x + reach * leave.x, start.y + reach * leave.y),
            Pt::new(stop.x - reach * arrive.x, stop.y - reach * arrive.y),
            stop,
        ));
        start = stop;
    }
    curves
}

/// Finds the centre and the angles of an arc given by its two ends, as in
/// the implementation notes of the SVG specification.
fn locate(from: Pt, arc: &Arc) -> Ellipse {
    let (sin, cos) = arc.rotation.to_radians().sin_cos();
    let (mut rx, mut ry) = (arc.radius_x.abs(), arc.radius_y.abs());
    let half = Pt::new((from.x - arc.to.x) / 2.0, (from.y - arc.to.y) / 2.0);
    // The start point in the frame of the ellipse, centred between the ends.
    let x = cos * half.x + sin * half.y;
    let y = -sin * half.x + cos * half.y;
    // Radii too small to reach both ends grow until they just do.
    let shortfall = (x * x) / (rx * rx) + (y * y) / (ry * ry);
    if shortfall > 1.0 {
        rx *= shortfall.sqrt();
        ry *= shortfall.sqrt();
    }
    let spread = rx * rx * y * y + ry * ry * x * x;
    let room = (rx * rx * ry * ry - spread).max(0.0);
    let side = if arc.large == arc.sweep { -1.0 } else { 1.0 };
    let factor = side * (room / spread).sqrt();
    let (cx, cy) = (factor * rx * y / ry, -factor * ry * x / rx);
    let start = ((y - cy) / ry).atan2((x - cx) / rx);
    let stop = ((-y - cy) / ry).atan2((-x - cx) / rx);
    let mut extent = stop - start;
    if arc.sweep && extent < 0.0 {
        extent += TAU;
    } else if !arc.sweep && extent > 0.0 {
        extent -= TAU;
    }
    Ellipse {
        centre: Pt::new(
            cos * cx - sin * cy + (from.x + arc.to.x) / 2.0,
            sin * cx + cos * cy + (from.y + arc.to.y) / 2.0,
        ),
        radius_x: rx,
        radius_y: ry,
        cos,
        sin,
        start,
        extent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circular(radius: f64, large: bool, sweep: bool, to: Pt) -> Arc {
        Arc {
            radius_x: radius,
            radius_y: radius,
            rotation: 0.0,
            large,
            sweep,
            to,
        }
    }

    /// Points along the curves, to check them against the ellipse.
    fn samples(from: Pt, curves: &[Seg]) -> Vec<Pt> {
        let mut points = Vec::new();
        let mut start = from;
        for curve in curves {
            let Seg::Curve(first, second, end) = *curve else {
                panic!("an arc gives curves");
            };
            for step in 0..=8 {
                let t = f64::from(step) / 8.0;
                let a = start.towards(first, t);
                let b = first.towards(second, t);
                let c = second.towards(end, t);
                points.push(a.towards(b, t).towards(b.towards(c, t), t));
            }
            start = end;
        }
        points
    }

    #[test]
    fn a_half_circle_is_two_curves_on_the_circle() {
        let from = Pt::new(3.0, 12.0);
        let to = Pt::new(21.0, 12.0);
        let curves = to_curves(from, &circular(9.0, false, true, to));
        assert_eq!(curves.len(), 2);
        assert_eq!(curves[1].end(), to);
        // Clockwise on screen from the left goes over the top.
        let top = curves[0].end();
        assert!((top.x - 12.0).abs() < 1e-9 && (top.y - 3.0).abs() < 1e-9);
        for point in samples(from, &curves) {
            assert!((point.distance(Pt::new(12.0, 12.0)) - 9.0).abs() < 0.01);
        }
    }

    #[test]
    fn the_flags_pick_one_of_the_four_arcs() {
        let from = Pt::new(0.0, 0.0);
        let to = Pt::new(10.0, 0.0);
        // Radius ten puts the two possible centres above and below.
        for (large, sweep, centre_y, pieces) in [
            (false, true, 8.660_254, 1),
            (false, false, -8.660_254, 1),
            (true, true, -8.660_254, 4),
            (true, false, 8.660_254, 4),
        ] {
            let curves = to_curves(from, &circular(10.0, large, sweep, to));
            assert_eq!(curves.len(), pieces, "large {large}, sweep {sweep}");
            let centre = Pt::new(5.0, centre_y);
            for point in samples(from, &curves) {
                assert!(
                    (point.distance(centre) - 10.0).abs() < 0.01,
                    "large {large}, sweep {sweep}: {point:?}"
                );
            }
        }
    }

    #[test]
    fn radii_that_are_too_small_grow_to_a_half_circle() {
        let from = Pt::new(0.0, 0.0);
        let to = Pt::new(10.0, 0.0);
        let curves = to_curves(from, &circular(1.0, false, true, to));
        assert_eq!(curves.len(), 2);
        for point in samples(from, &curves) {
            assert!((point.distance(Pt::new(5.0, 0.0)) - 5.0).abs() < 0.01);
        }
    }

    #[test]
    fn a_turned_ellipse_keeps_its_ends_and_its_shape() {
        let from = Pt::new(4.0, 12.0);
        let arc = Arc {
            radius_x: 8.0,
            radius_y: 4.0,
            rotation: 90.0,
            large: false,
            sweep: true,
            to: Pt::new(8.0, 20.0),
        };
        let curves = to_curves(from, &arc);
        assert_eq!(curves.len(), 1);
        assert_eq!(curves[0].end(), arc.to);
        // Turned a quarter, the long axis is vertical. Anticlockwise would
        // go around 8,12; clockwise goes around 4,20.
        for point in samples(from, &curves) {
            let (dx, dy) = (point.x - 4.0, point.y - 20.0);
            let off = (dx / 4.0).powi(2) + (dy / 8.0).powi(2) - 1.0;
            assert!(off.abs() < 0.01, "{point:?}");
        }
    }

    #[test]
    fn degenerate_arcs_follow_the_specification() {
        let from = Pt::new(1.0, 1.0);
        assert!(to_curves(from, &circular(5.0, false, true, from)).is_empty());
        let to = Pt::new(4.0, 5.0);
        assert_eq!(
            to_curves(from, &circular(0.0, false, true, to)),
            [Seg::Line(to)]
        );
    }
}
