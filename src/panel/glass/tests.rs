#[cfg(feature = "dev")]
mod frames;

use super::*;
use crate::geometry::{Point, Step};
use crate::motion::Pace;
use crate::panel::morph::Morph;
use crate::reveal::Target;
use crate::shell::outline;

/// The outline of a shell as a polygon with many short sides.
fn polygon(shell: &ShellGeometry) -> Vec<Point> {
    let shape = outline(shell);
    let mut points = vec![shape.start];
    for step in shape.steps {
        let from = *points.last().unwrap();
        match step {
            Step::Line(end) => points.push(end),
            Step::Curve(first, second, end) => points.extend((1..=40).map(|part| {
                let t = part as f32 / 40.0;
                let (a, b) = ((1.0 - t).powi(3), 3.0 * t * (1.0 - t).powi(2));
                let (c, d) = (3.0 * t * t * (1.0 - t), t.powi(3));
                Point::new(
                    a * from.x + b * first.x + c * second.x + d * end.x,
                    a * from.y + b * first.y + c * second.y + d * end.y,
                )
            })),
        }
    }
    points
}

fn holds(polygon: &[Point], at: Point) -> bool {
    let mut inside = false;
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        if (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

/// Points all along the edge of a pane, except its top, which is on the
/// edge of the screen.
fn edge_of(pane: &Pane) -> Vec<Point> {
    let right = pane.left + pane.width;
    let bottom = pane.top + pane.height;
    let mut points = Vec::new();
    for part in 0..=40 {
        let (sin, cos) = (part as f32 / 40.0 * std::f32::consts::FRAC_PI_2).sin_cos();
        let (x, y) = (pane.corner * (1.0 - cos), pane.corner * (1.0 - sin));
        points.push(Point::new(pane.left + x, bottom - y));
        points.push(Point::new(right - x, bottom - y));
    }
    points
}

fn moving(from: Target, to: Target) -> Vec<ShellGeometry> {
    let mut morph = Morph::new(from);
    morph.go(0.0, to, Pace::Full);
    (0..80)
        .map(|frame| morph.shape(f64::from(frame) / 60.0, 400.0))
        .collect()
}

#[test]
fn the_blur_stays_inside_the_shell_all_the_way() {
    for (from, to) in [(Target::Small, Target::Open), (Target::Open, Target::Small)] {
        let mut before = None;
        for shell in moving(from, to) {
            if let Some(pane) = pane(&shell, before.as_ref(), 1.0) {
                let shape = polygon(&shell);
                for point in edge_of(&pane) {
                    assert!(holds(&shape, point), "{point:?} of {pane:?} in {shell:?}");
                }
            }
            before = Some(shell);
        }
    }
}

#[test]
fn a_blur_that_is_a_frame_late_does_not_stick_out_of_a_closing_panel() {
    let shells = moving(Target::Open, Target::Small);
    let mut compared = 0;
    for three in shells.windows(3) {
        let Some(late) = pane(&three[1], Some(&three[0]), 1.0) else {
            continue;
        };
        let now = &three[2];
        // Less than the light along the edge is wide.
        assert!(
            late.top + late.height <= now.height + 1.0,
            "{late:?} {now:?}"
        );
        assert!(late.left >= now.left - 1.0, "{late:?} {now:?}");
        compared += 1;
    }
    assert!(compared > 3);
}

#[test]
fn the_small_notch_has_no_blur() {
    for shell in moving(Target::Hidden, Target::Small) {
        assert_eq!(pane(&shell, None, 1.0), None, "{shell:?}");
    }
    let open = ShellGeometry::open(10.0);
    let pane = pane(&open, None, 2.0).unwrap();
    assert_eq!(pane.left, 2.0 * (10.0 + BLUR_INSET));
    assert_eq!(pane.height, 2.0 * (open.height - BLUR_INSET));
}
