//! The icons that change shape: pure models that turn a progress from 0 to
//! 1 into geometry on the icon grid. The caller owns the progress, so it
//! can follow a spring, a finger or a plain timer.

use super::Style;
use super::path::Path;
use crate::geometry::{Point, Step};
use crate::theme::icons::SEAM_CLOSED_AT;

/// How far a quarter circle's control points lie from its ends, as a part
/// of the radius.
const QUARTER_REACH: f32 = 0.552_284_8;

/// The corners of the play triangle: top left, tip, bottom left.
pub const PLAY: [Point; 3] = [
    Point::new(8.0, 5.0),
    Point::new(20.0, 12.0),
    Point::new(8.0, 19.0),
];
/// The left side of both pause bars, and what they share.
pub const PAUSE_LEFT: [f32; 2] = [6.0, 14.0];
pub const PAUSE_WIDTH: f32 = 4.0;
pub const PAUSE_TOP: f32 = 5.0;
pub const PAUSE_BOTTOM: f32 = 19.0;

/// The check mark: start, corner, end.
pub const CHECK: [Point; 3] = [
    Point::new(4.0, 12.5),
    Point::new(9.0, 17.5),
    Point::new(20.0, 6.5),
];

fn mix(from: Point, to: Point, t: f32) -> Point {
    Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t)
}

/// The play triangle at 0, the two bars of pause at 1.
///
/// The triangle is cut in two along a vertical seam. The left part becomes
/// the left bar and the right part, with the tip, the right one. Filled,
/// both parts are closed shapes all along. As an outline the seam must not
/// show while the parts still touch, so each part is drawn as an open line
/// whose ends grow along the seam until they meet.
pub fn play_pause(progress: f32, style: Style) -> Path {
    let t = progress.clamp(0.0, 1.0);
    let [top, tip, bottom] = PLAY;
    // Where the seam crosses the two slanted sides of the triangle.
    let seam = (PAUSE_LEFT[0] + PAUSE_WIDTH + PAUSE_LEFT[1]) / 2.0;
    let along = (seam - top.x) / (tip.x - top.x);
    let (seam_top, seam_bottom) = (mix(top, tip, along), mix(bottom, tip, along));
    let bar = |left: f32| {
        let right = left + PAUSE_WIDTH;
        [
            Point::new(left, PAUSE_TOP),
            Point::new(right, PAUSE_TOP),
            Point::new(right, PAUSE_BOTTOM),
            Point::new(left, PAUSE_BOTTOM),
        ]
    };
    // Corner by corner, clockwise from the top left. Each part lists the
    // two corners on the seam next to each other.
    let left = [top, seam_top, seam_bottom, bottom];
    let right = [seam_top, tip, tip, seam_bottom];
    let (left_bar, right_bar) = (bar(PAUSE_LEFT[0]), bar(PAUSE_LEFT[1]));
    let now = |from: [Point; 4], to: [Point; 4]| [0, 1, 2, 3].map(|i| mix(from[i], to[i], t));
    let (left, right) = (now(left, left_bar), now(right, right_bar));
    let mut path = Path::default();
    match style {
        Style::Filled => {
            path.push_lines(&left, true);
            path.push_lines(&right, true);
        }
        Style::Outline => {
            let closed = (t / SEAM_CLOSED_AT).min(1.0);
            // The seam side of the left part runs from corner 1 to 2, that
            // of the right part from corner 3 back to 0.
            path.push_lines(&seamed([left[1], left[0], left[3], left[2]], closed), false);
            path.push_lines(
                &seamed([right[0], right[1], right[2], right[3]], closed),
                false,
            );
        }
    }
    path
}

/// A line around four corners whose first and last lie on the seam, with
/// both ends grown along the seam by `closed`: not at all at 0, until they
/// meet in its middle at 1.
fn seamed(corners: [Point; 4], closed: f32) -> [Point; 6] {
    let [first, second, third, last] = corners;
    let middle = mix(first, last, 0.5);
    [
        mix(first, middle, closed),
        first,
        second,
        third,
        last,
        mix(last, middle, closed),
    ]
}

/// The check mark, drawn from its start for the given part of its length.
/// At 0 there is nothing yet.
pub fn check(progress: f32) -> Path {
    let mut path = Path::default();
    path.push_lines(&trimmed(&CHECK, progress), false);
    path
}

/// The first `part` of the length of a line through `points`.
fn trimmed(points: &[Point], part: f32) -> Vec<Point> {
    let length = |from: Point, to: Point| (to.x - from.x).hypot(to.y - from.y);
    let total: f32 = points.windows(2).map(|pair| length(pair[0], pair[1])).sum();
    let mut left = total * part.clamp(0.0, 1.0);
    let mut kept = Vec::with_capacity(points.len());
    if left <= 0.0 {
        return kept;
    }
    kept.extend(points.first());
    for pair in points.windows(2) {
        let piece = length(pair[0], pair[1]);
        if piece <= 0.0 {
            continue;
        }
        if left < piece {
            kept.push(mix(pair[0], pair[1], left / piece));
            break;
        }
        kept.push(pair[1]);
        left -= piece;
    }
    kept
}

/// The part of a slash that is drawn at `progress`: it grows from its
/// first end. Nothing at 0.
pub fn slash(ends: (Point, Point), progress: f32) -> Option<(Point, Point)> {
    let t = progress.clamp(0.0, 1.0);
    (t > 0.0).then(|| (ends.0, mix(ends.0, ends.1, t)))
}

/// The outline of everything within `radius` of the line from `from` to
/// `to`: a closed subpath with round ends. `direction` is used when the
/// line has no length of its own.
pub fn capsule(from: Point, to: Point, radius: f32, direction: Point) -> (Point, [Step; 5]) {
    let mut along = Point::new(to.x - from.x, to.y - from.y);
    if along.x.hypot(along.y) <= f32::EPSILON {
        along = direction;
    }
    let length = along.x.hypot(along.y).max(f32::EPSILON);
    // Unit steps along the line and across it, scaled to the radius.
    let ahead = Point::new(along.x / length * radius, along.y / length * radius);
    let aside = Point::new(-ahead.y, ahead.x);
    let offset = |centre: Point, by: Point, sign: f32| {
        Point::new(centre.x + by.x * sign, centre.y + by.y * sign)
    };
    // A quarter turn around `centre`, from its point at `leave` to the one
    // at `arrive`, both given as offsets from the centre.
    let quarter = |centre: Point, leave: Point, arrive: Point| {
        let start = offset(centre, leave, 1.0);
        let end = offset(centre, arrive, 1.0);
        Step::Curve(
            offset(start, arrive, QUARTER_REACH),
            offset(end, leave, QUARTER_REACH),
            end,
        )
    };
    let behind = Point::new(-ahead.x, -ahead.y);
    let other_side = Point::new(-aside.x, -aside.y);
    (
        offset(from, aside, 1.0),
        [
            quarter(from, aside, behind),
            quarter(from, behind, other_side),
            Step::Line(offset(to, other_side, 1.0)),
            quarter(to, other_side, ahead),
            quarter(to, ahead, aside),
        ],
    )
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;
