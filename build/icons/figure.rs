//! The geometry every source element is reduced to: figures made of
//! straight lines and cubic curves, on the 24 unit grid.

/// A position on the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

impl Pt {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The point a fraction `t` of the way to `other`.
    pub fn towards(self, other: Self, t: f64) -> Self {
        Self::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
        )
    }

    pub fn distance(self, other: Self) -> f64 {
        (other.x - self.x).hypot(other.y - self.y)
    }
}

/// One step of a figure, ending in a point on the figure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Line(Pt),
    /// A cubic curve: two control points, then the end.
    Curve(Pt, Pt, Pt),
}

impl Seg {
    pub fn end(&self) -> Pt {
        match *self {
            Self::Line(end) | Self::Curve(_, _, end) => end,
        }
    }
}

/// One uninterrupted line.
#[derive(Clone, Debug, PartialEq)]
pub struct Fig {
    pub start: Pt,
    pub segs: Vec<Seg>,
    /// Whether a straight line joins the end back to the start.
    pub closed: bool,
}

impl Fig {
    /// Every point that lies on the figure and starts or ends a step.
    pub fn corners(&self) -> impl Iterator<Item = Pt> + '_ {
        std::iter::once(self.start).chain(self.segs.iter().map(Seg::end))
    }
}

/// Lengths below this are the same place on the grid.
pub const TINY: f64 = 1e-6;

/// A circle as four quarter curves, starting at its rightmost point and
/// going clockwise on screen.
pub fn circle(centre: Pt, radius: f64) -> Fig {
    let rim = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (1.0, 0.0)]
        .map(|(dx, dy)| Pt::new(centre.x + radius * dx, centre.y + radius * dy));
    let segs = rim
        .windows(2)
        .map(|pair| quarter_curve(centre, pair[0], pair[1]))
        .collect();
    Fig {
        start: rim[0],
        segs,
        closed: true,
    }
}

/// How far the control points of a quarter circle lie from its ends, as a
/// part of the radius.
const QUARTER_REACH: f64 = 0.552_284_749_830_793_4;

/// The quarter circle around `centre` from `from` to `to`.
fn quarter_curve(centre: Pt, from: Pt, to: Pt) -> Seg {
    // At each end the curve leaves at a right angle to its radius, which is
    // the direction of the other end's radius.
    let first = Pt::new(
        from.x + (to.x - centre.x) * QUARTER_REACH,
        from.y + (to.y - centre.y) * QUARTER_REACH,
    );
    let second = Pt::new(
        to.x + (from.x - centre.x) * QUARTER_REACH,
        to.y + (from.y - centre.y) * QUARTER_REACH,
    );
    Seg::Curve(first, second, to)
}

/// A rectangle with corners of `radius`, starting after its top-left
/// corner and going clockwise.
pub fn rounded_rect(x: f64, y: f64, width: f64, height: f64, radius: f64) -> Fig {
    let (right, bottom) = (x + width, y + height);
    if radius < TINY {
        return Fig {
            start: Pt::new(x, y),
            segs: vec![
                Seg::Line(Pt::new(right, y)),
                Seg::Line(Pt::new(right, bottom)),
                Seg::Line(Pt::new(x, bottom)),
            ],
            closed: true,
        };
    }
    let r = radius;
    let corner = |cx: f64, cy: f64, from: Pt, to: Pt| quarter_curve(Pt::new(cx, cy), from, to);
    let start = Pt::new(x + r, y);
    let stops = [
        Pt::new(right - r, y),
        Pt::new(right, y + r),
        Pt::new(right, bottom - r),
        Pt::new(right - r, bottom),
        Pt::new(x + r, bottom),
        Pt::new(x, bottom - r),
        Pt::new(x, y + r),
    ];
    let mut segs = Vec::with_capacity(8);
    // Sides with no length between two corners are left out.
    let side = |segs: &mut Vec<Seg>, from: Pt, to: Pt| {
        if from.distance(to) > TINY {
            segs.push(Seg::Line(to));
        }
    };
    side(&mut segs, start, stops[0]);
    segs.push(corner(right - r, y + r, stops[0], stops[1]));
    side(&mut segs, stops[1], stops[2]);
    segs.push(corner(right - r, bottom - r, stops[2], stops[3]));
    side(&mut segs, stops[3], stops[4]);
    segs.push(corner(x + r, bottom - r, stops[4], stops[5]));
    side(&mut segs, stops[5], stops[6]);
    segs.push(corner(x + r, y + r, stops[6], start));
    Fig {
        start,
        segs,
        closed: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The point halfway along a curve.
    fn middle(from: Pt, seg: &Seg) -> Pt {
        match *seg {
            Seg::Line(end) => from.towards(end, 0.5),
            Seg::Curve(first, second, end) => {
                let a = from.towards(first, 0.5);
                let b = first.towards(second, 0.5);
                let c = second.towards(end, 0.5);
                a.towards(b, 0.5).towards(b.towards(c, 0.5), 0.5)
            }
        }
    }

    #[test]
    fn a_circle_is_four_curves_that_stay_on_its_rim() {
        let centre = Pt::new(12.0, 12.0);
        let fig = circle(centre, 9.0);
        assert!(fig.closed);
        assert_eq!(fig.start, Pt::new(21.0, 12.0));
        assert_eq!(fig.segs.len(), 4);
        assert_eq!(fig.segs[3].end(), fig.start);
        let mut from = fig.start;
        for seg in &fig.segs {
            assert!((centre.distance(seg.end()) - 9.0).abs() < 1e-9);
            assert!((centre.distance(middle(from, seg)) - 9.0).abs() < 0.01);
            from = seg.end();
        }
        // Clockwise on screen: the first quarter goes down from the right.
        assert!((fig.segs[0].end().y - 21.0).abs() < 1e-9);
    }

    #[test]
    fn a_rounded_rectangle_has_four_sides_and_four_corners() {
        let fig = rounded_rect(4.0, 5.0, 16.0, 14.0, 3.0);
        assert!(fig.closed);
        assert_eq!(fig.start, Pt::new(7.0, 5.0));
        assert_eq!(fig.segs.len(), 8);
        assert_eq!(fig.segs[0], Seg::Line(Pt::new(17.0, 5.0)));
        assert_eq!(fig.segs[1].end(), Pt::new(20.0, 8.0));
        assert_eq!(fig.segs[7].end(), fig.start);
        for corner in fig.corners() {
            assert!((4.0..=20.0).contains(&corner.x) && (5.0..=19.0).contains(&corner.y));
        }
    }

    #[test]
    fn a_pill_has_no_sides_between_its_round_ends() {
        let fig = rounded_rect(9.0, 3.0, 6.0, 12.0, 3.0);
        // Two long sides and four quarter curves.
        assert_eq!(fig.segs.len(), 6);
    }

    #[test]
    fn a_rectangle_without_radius_has_plain_corners() {
        let fig = rounded_rect(2.0, 2.0, 4.0, 4.0, 0.0);
        assert_eq!(fig.start, Pt::new(2.0, 2.0));
        assert_eq!(fig.segs.len(), 3);
    }
}
