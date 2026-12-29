use super::*;
use crate::geometry::Subpath;
use crate::icons::Icon;

fn corners(subpath: &Subpath<'_>) -> Vec<Point> {
    std::iter::once(subpath.start)
        .chain(subpath.steps.iter().map(Step::end))
        .collect()
}

fn distance(a: Point, b: Point) -> f32 {
    (b.x - a.x).hypot(b.y - a.y)
}

/// Total length of a subpath of straight lines.
fn length(subpath: &Subpath<'_>) -> f32 {
    corners(subpath)
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum()
}

/// How far `point` is from the line between `from` and `to`.
fn distance_to_line(point: Point, from: Point, to: Point) -> f32 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let along = ((point.x - from.x) * dx + (point.y - from.y) * dy) / (dx * dx + dy * dy);
    let nearest = mix(from, to, along.clamp(0.0, 1.0));
    distance(point, nearest)
}

#[test]
fn the_change_starts_on_the_play_icon() {
    // Filled, the two parts together are the triangle: they share the
    // seam, and their other corners are those of the icon.
    let path = play_pause(0.0, Style::Filled);
    let subpaths = path.subpaths();
    assert_eq!(subpaths.len(), 2);
    let icon = corners(&Icon::Play.outline().stroke[0]);
    assert_eq!(icon, PLAY);
    let (left, right) = (corners(&subpaths[0]), corners(&subpaths[1]));
    assert_eq!((left[0], left[3]), (PLAY[0], PLAY[2]));
    assert_eq!(right[1], PLAY[1]);
    assert_eq!((left[1], left[2]), (right[0], right[2]));
    for seam in [left[1], left[2]] {
        assert_eq!(seam.x, 12.0);
        assert!(
            distance_to_line(seam, PLAY[0], PLAY[1]).min(distance_to_line(seam, PLAY[2], PLAY[1]))
                < 1e-4
        );
    }
}

#[test]
fn the_outline_shows_no_seam_at_the_start() {
    let path = play_pause(0.0, Style::Outline);
    let subpaths = path.subpaths();
    assert_eq!(subpaths.len(), 2);
    assert!(subpaths.iter().all(|subpath| !subpath.closed));
    // Every line piece lies on a side of the triangle.
    for subpath in &subpaths {
        for pair in corners(subpath).windows(2) {
            let middle = mix(pair[0], pair[1], 0.5);
            let off = [(0, 1), (1, 2), (2, 0)]
                .map(|(a, b)| distance_to_line(middle, PLAY[a], PLAY[b]))
                .into_iter()
                .fold(f32::MAX, f32::min);
            assert!(off < 1e-4, "{middle:?} is not on the triangle");
        }
    }
    // And together they are as long as its three sides.
    let around =
        distance(PLAY[0], PLAY[1]) + distance(PLAY[1], PLAY[2]) + distance(PLAY[2], PLAY[0]);
    let drawn: f32 = subpaths.iter().map(length).sum();
    assert!((drawn - around).abs() < 1e-3);
}

#[test]
fn the_change_ends_on_the_pause_icon() {
    let icon: Vec<Vec<Point>> = Icon::Pause.outline().stroke.iter().map(corners).collect();
    assert_eq!(icon.len(), 2);
    let filled = play_pause(1.0, Style::Filled);
    for (bar, expected) in filled.subpaths().iter().zip(&icon) {
        assert!(bar.closed);
        assert_eq!(&corners(bar), expected);
    }
    // The outline is closed in all but name: its two ends meet.
    let outline = play_pause(1.0, Style::Outline);
    for (bar, expected) in outline.subpaths().iter().zip(&icon) {
        let drawn = corners(bar);
        assert_eq!(drawn.first(), drawn.last());
        for corner in expected {
            assert!(drawn.contains(corner), "{corner:?} is missing");
        }
        let around = 2.0 * (PAUSE_WIDTH + PAUSE_BOTTOM - PAUSE_TOP);
        assert!((length(bar) - around).abs() < 1e-3);
    }
}

#[test]
fn the_seam_of_the_outline_is_closed_early_and_stays_closed() {
    for progress in [SEAM_CLOSED_AT, 0.5, 0.8] {
        for subpath in &play_pause(progress, Style::Outline).subpaths() {
            let drawn = corners(subpath);
            assert_eq!(drawn.first(), drawn.last(), "at {progress}");
        }
    }
    let half = play_pause(SEAM_CLOSED_AT / 2.0, Style::Outline);
    for subpath in &half.subpaths() {
        let drawn = corners(subpath);
        assert_ne!(drawn.first(), drawn.last());
    }
}

#[test]
fn the_parts_move_steadily_and_stay_inside_the_icon() {
    // From the first step on: at the very start the two corners at the
    // tip are one point, and the right part has a corner less.
    let mut before = play_pause(0.05, Style::Filled);
    for step in 2..=20 {
        let progress = step as f32 / 20.0;
        let now = play_pause(progress, Style::Filled);
        for (was, is) in before.subpaths().iter().zip(&now.subpaths()) {
            for (a, b) in corners(was).iter().zip(&corners(is)) {
                assert!(distance(*a, *b) < 0.6, "a jump at {progress}");
                assert!((5.0..=20.0).contains(&b.x) && (5.0..=19.0).contains(&b.y));
            }
        }
        before = now;
    }
}

#[test]
fn progress_outside_the_range_is_one_of_the_ends() {
    for style in Style::ALL {
        assert_eq!(play_pause(-1.0, style), play_pause(0.0, style));
        assert_eq!(play_pause(2.0, style), play_pause(1.0, style));
    }
    assert_eq!(check(-1.0), check(0.0));
    assert_eq!(check(2.0), check(1.0));
    let ends = (Point::new(4.0, 4.0), Point::new(20.0, 20.0));
    assert_eq!(slash(ends, -1.0), None);
    assert_eq!(slash(ends, 2.0), Some(ends));
}

#[test]
fn the_check_ends_as_the_check_icon_and_starts_as_nothing() {
    assert!(check(0.0).is_empty());
    let whole = check(1.0);
    let icon = corners(&Icon::Check.outline().stroke[0]);
    assert_eq!(corners(&whole.subpaths()[0]), icon);
    assert_eq!(icon, CHECK);
}

#[test]
fn the_check_grows_evenly_along_its_length() {
    let whole = length(&check(1.0).subpaths()[0]);
    for step in 1..=10 {
        let progress = step as f32 / 10.0;
        let path = check(progress);
        let subpath = path.subpaths()[0];
        assert!(
            (length(&subpath) - whole * progress).abs() < 1e-3,
            "at {progress}"
        );
        // What is drawn lies on the mark.
        for corner in corners(&subpath) {
            let off = distance_to_line(corner, CHECK[0], CHECK[1])
                .min(distance_to_line(corner, CHECK[1], CHECK[2]));
            assert!(off < 1e-4);
        }
    }
    // The corner is passed after the short first stroke.
    assert_eq!(check(0.2).subpaths()[0].steps.len(), 1);
    assert_eq!(check(0.5).subpaths()[0].steps.len(), 2);
}

#[test]
fn a_slash_grows_from_its_first_end() {
    let ends = (Point::new(4.0, 4.0), Point::new(20.0, 20.0));
    assert_eq!(slash(ends, 0.0), None);
    assert_eq!(slash(ends, 0.5), Some((ends.0, Point::new(12.0, 12.0))));
    assert_eq!(slash(ends, 1.0), Some(ends));
}

/// Points along a subpath, a few on every step.
fn samples(start: Point, steps: &[Step]) -> Vec<Point> {
    let mut points = vec![start];
    let mut from = start;
    for step in steps {
        for part in 1..=8 {
            let t = part as f32 / 8.0;
            points.push(match *step {
                Step::Line(end) => mix(from, end, t),
                Step::Curve(first, second, end) => {
                    let (a, b, c) = (
                        mix(from, first, t),
                        mix(first, second, t),
                        mix(second, end, t),
                    );
                    mix(mix(a, b, t), mix(b, c, t), t)
                }
            });
        }
        from = step.end();
    }
    points
}

#[test]
fn a_capsule_keeps_its_distance_from_the_line_all_around() {
    let (from, to) = (Point::new(4.0, 4.0), Point::new(14.0, 9.0));
    let (start, steps) = capsule(from, to, 2.5, Point::new(1.0, 0.0));
    // The subpath closes with a straight side back to the start.
    let mut around = steps.to_vec();
    around.push(Step::Line(start));
    for point in samples(start, &around) {
        let off = distance_to_line(point, from, to);
        assert!((off - 2.5).abs() < 0.01, "{point:?} is {off} away");
    }
}

#[test]
fn a_capsule_around_a_point_is_a_circle() {
    let at = Point::new(6.0, 6.0);
    let (start, steps) = capsule(at, at, 2.0, Point::new(1.0, 1.0));
    for point in samples(start, &steps) {
        assert!((distance(point, at) - 2.0).abs() < 0.01);
    }
}
