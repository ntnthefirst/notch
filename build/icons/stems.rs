//! Finds what the app snaps to the pixel grid when it draws an icon small:
//! the straight horizontal and vertical lines, and the outermost points of
//! curves. Curves are cut at those points first, so every one of them is a
//! corner of its figure.

use super::figure::{Fig, Pt, Seg, TINY};

/// A figure no larger than this in both directions is a dot: it snaps as a
/// whole, by its centre, so it keeps its shape.
const DOT: f64 = 2.0;
/// Stems closer together than this are one stem.
const SAME: f64 = 0.02;
/// A turning point this close to the end of a curve is that end.
const AT_END: f64 = 1e-4;

/// A coordinate to snap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stem {
    pub at: f64,
    /// How wide the thing here is besides its line: nothing for a straight
    /// line or the outermost point of a curve, the size of a dot.
    pub across: f64,
}

/// The coordinates to snap: `x` for vertical stems, `y` for horizontal ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stems {
    pub x: Vec<Stem>,
    pub y: Vec<Stem>,
}

/// Cuts every curve of the figure where it turns back horizontally or
/// vertically. Afterwards each curve stays within the box of its two ends.
pub fn cut_at_turns(figure: &Fig) -> Fig {
    let mut segs = Vec::with_capacity(figure.segs.len());
    let mut from = figure.start;
    for seg in &figure.segs {
        match *seg {
            Seg::Line(_) => segs.push(*seg),
            Seg::Curve(first, second, end) => cut_curve([from, first, second, end], &mut segs),
        }
        from = seg.end();
    }
    Fig {
        start: figure.start,
        segs,
        closed: figure.closed,
    }
}

/// Which coordinate a curve turns back in.
#[derive(Clone, Copy, PartialEq)]
enum Axis {
    X,
    Y,
}

fn cut_curve(curve: [Pt; 4], out: &mut Vec<Seg>) {
    let mut turns: Vec<(f64, Axis)> = Vec::new();
    for axis in [Axis::X, Axis::Y] {
        let along = |pt: Pt| if axis == Axis::X { pt.x } else { pt.y };
        for t in turning_points(curve.map(along)) {
            turns.push((t, axis));
        }
    }
    turns.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rest = curve;
    let mut done = 0.0;
    for (t, axis) in turns {
        // The part already cut off shortens what `t` is measured along.
        let local = (t - done) / (1.0 - done);
        if !(AT_END..=1.0 - AT_END).contains(&local) {
            continue;
        }
        let (mut head, mut tail) = split(rest, local);
        // At a turn the curve runs exactly along the other axis.
        match axis {
            Axis::X => (head[2].x, tail[1].x) = (head[3].x, head[3].x),
            Axis::Y => (head[2].y, tail[1].y) = (head[3].y, head[3].y),
        }
        out.push(Seg::Curve(head[1], head[2], head[3]));
        rest = tail;
        done = t;
    }
    out.push(Seg::Curve(rest[1], rest[2], rest[3]));
}

/// Where between its ends a curve with these coordinates turns back.
fn turning_points(values: [f64; 4]) -> Vec<f64> {
    let [p0, p1, p2, p3] = values;
    // A third of the derivative is `a t^2 + b t + c`.
    let a = (p1 - p0) - 2.0 * (p2 - p1) + (p3 - p2);
    let b = 2.0 * ((p2 - p1) - (p1 - p0));
    let c = p1 - p0;
    let mut roots = Vec::new();
    if a.abs() < TINY {
        if b.abs() > TINY {
            roots.push(-c / b);
        }
    } else {
        let discriminant = b * b - 4.0 * a * c;
        // Where the roots meet the curve only pauses; it does not turn.
        if discriminant > TINY {
            let root = discriminant.sqrt();
            roots.push((-b - root) / (2.0 * a));
            roots.push((-b + root) / (2.0 * a));
        }
    }
    roots.retain(|t| (AT_END..=1.0 - AT_END).contains(t));
    roots
}

/// Both halves of a curve cut at `t`.
fn split(curve: [Pt; 4], t: f64) -> ([Pt; 4], [Pt; 4]) {
    let [p0, p1, p2, p3] = curve;
    let (a, b, c) = (p0.towards(p1, t), p1.towards(p2, t), p2.towards(p3, t));
    let (d, e) = (a.towards(b, t), b.towards(c, t));
    let middle = d.towards(e, t);
    ([p0, a, d, middle], [middle, e, c, p3])
}

/// The stems of figures whose curves were cut by [`cut_at_turns`].
pub fn find(figures: &[Fig]) -> Stems {
    let mut stems = Stems::default();
    for figure in figures {
        let (low, high) = bounds(figure);
        if high.x - low.x <= DOT && high.y - low.y <= DOT {
            let (wide, tall) = (high.x - low.x, high.y - low.y);
            stems.x.push(Stem {
                at: (low.x + high.x) / 2.0,
                across: wide,
            });
            stems.y.push(Stem {
                at: (low.y + high.y) / 2.0,
                across: tall,
            });
            continue;
        }
        let mut from = figure.start;
        for seg in &figure.segs {
            match *seg {
                Seg::Line(end) => straight(from, end, &mut stems),
                Seg::Curve(first, second, end) => {
                    // A curve leaves along its first control point that is
                    // not the start itself, and arrives the same way.
                    let leave = [first, second, end];
                    let arrive = [second, first, from];
                    tangent(from, &leave, &mut stems);
                    tangent(end, &arrive, &mut stems);
                }
            }
            from = seg.end();
        }
        if figure.closed {
            straight(from, figure.start, &mut stems);
        }
    }
    tidy(&mut stems.x);
    tidy(&mut stems.y);
    stems
}

/// The corners of the box around the corners of a figure.
fn bounds(figure: &Fig) -> (Pt, Pt) {
    let mut low = figure.start;
    let mut high = figure.start;
    for corner in figure.corners() {
        low = Pt::new(low.x.min(corner.x), low.y.min(corner.y));
        high = Pt::new(high.x.max(corner.x), high.y.max(corner.y));
    }
    (low, high)
}

fn straight(from: Pt, to: Pt, stems: &mut Stems) {
    let (dx, dy) = ((to.x - from.x).abs(), (to.y - from.y).abs());
    if dx < TINY && dy > TINY {
        stems.x.push(Stem {
            at: from.x,
            across: 0.0,
        });
    } else if dy < TINY && dx > TINY {
        stems.y.push(Stem {
            at: from.y,
            across: 0.0,
        });
    }
}

/// Adds a stem where a curve passes through `at` running along an axis.
fn tangent(at: Pt, towards: &[Pt], stems: &mut Stems) {
    let Some(next) = towards.iter().find(|pt| pt.distance(at) > TINY) else {
        return;
    };
    straight(at, *next, stems);
}

fn tidy(stems: &mut Vec<Stem>) {
    stems.sort_by(|a, b| a.at.total_cmp(&b.at));
    stems.dedup_by(|next, kept| {
        let same = (next.at - kept.at).abs() < SAME;
        if same {
            // A dot on a line follows the line, which has to stay sharp.
            kept.across = kept.across.min(next.across);
        }
        same
    });
}

#[cfg(test)]
mod tests {
    use super::super::figure::{circle, rounded_rect};
    use super::super::pathdata;
    use super::*;

    /// Where the stems are, when none of them is a dot.
    fn lines(stems: &[Stem]) -> Vec<f64> {
        assert!(stems.iter().all(|stem| stem.across == 0.0));
        stems.iter().map(|stem| stem.at).collect()
    }

    #[test]
    fn a_circle_snaps_at_its_four_outermost_points() {
        let stems = find(&[cut_at_turns(&circle(Pt::new(12.0, 12.0), 9.0))]);
        assert_eq!(lines(&stems.x), [3.0, 21.0]);
        assert_eq!(lines(&stems.y), [3.0, 21.0]);
    }

    #[test]
    fn a_rounded_rectangle_snaps_at_its_sides() {
        let stems = find(&[cut_at_turns(&rounded_rect(4.0, 5.0, 16.0, 14.0, 3.0))]);
        assert_eq!(lines(&stems.x), [4.0, 20.0]);
        assert_eq!(lines(&stems.y), [5.0, 19.0]);
    }

    #[test]
    fn a_dot_snaps_by_its_centre() {
        let stems = find(&[cut_at_turns(&circle(Pt::new(12.0, 7.5), 0.25))]);
        assert_eq!(
            stems.x,
            [Stem {
                at: 12.0,
                across: 0.5
            }]
        );
        assert_eq!(
            stems.y,
            [Stem {
                at: 7.5,
                across: 0.5
            }]
        );
    }

    #[test]
    fn a_dot_on_a_line_follows_the_line() {
        let mut figures = pathdata::parse("M12 11v6").unwrap();
        figures.push(cut_at_turns(&circle(Pt::new(12.0, 7.5), 0.5)));
        let stems = find(&figures);
        assert_eq!(lines(&stems.x), [12.0]);
        assert_eq!(
            stems.y,
            [Stem {
                at: 7.5,
                across: 1.0
            }]
        );
    }

    #[test]
    fn slanted_lines_have_no_stems() {
        let figures = pathdata::parse("M4 12l5 5L20 6").unwrap();
        assert_eq!(find(&figures), Stems::default());
    }

    #[test]
    fn straight_lines_snap_across_their_direction() {
        let figures = pathdata::parse("M5 12h14M12 5v14M4 4h6v6H4z").unwrap();
        let stems = find(&figures);
        assert_eq!(lines(&stems.x), [4.0, 10.0, 12.0]);
        assert_eq!(lines(&stems.y), [4.0, 10.0, 12.0]);
    }

    #[test]
    fn an_arc_is_cut_where_it_turns() {
        // A three-quarter circle around 12,12 that starts and ends on a
        // slant, so no curve end lies on an outermost point by itself.
        let figures = pathdata::parse("M5.636 18.364A9 9 0 1 1 18.364 18.364").unwrap();
        let before = figures[0].segs.len();
        let cut = cut_at_turns(&figures[0]);
        assert_eq!(cut.segs.len(), before + 3);
        let stems = find(std::slice::from_ref(&cut));
        assert_eq!(stems.x.len(), 2);
        assert!((stems.x[0].at - 3.0).abs() < 1e-3 && (stems.x[1].at - 21.0).abs() < 1e-3);
        assert_eq!(stems.y.len(), 1);
        assert!((stems.y[0].at - 3.0).abs() < 1e-3);
        // Cutting moved nothing: every corner is still on the circle.
        for corner in cut.corners() {
            assert!((corner.distance(Pt::new(12.0, 12.0)) - 9.0).abs() < 1e-2);
        }
    }

    #[test]
    fn a_curve_that_does_not_turn_is_left_whole() {
        let figures = pathdata::parse("M4 20C8 20 16 4 20 4").unwrap();
        assert_eq!(cut_at_turns(&figures[0]), figures[0]);
        // It runs level at both ends.
        assert_eq!(lines(&find(&figures).y), [4.0, 20.0]);
    }
}
