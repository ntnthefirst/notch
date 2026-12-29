use super::*;

fn close(a: Pt, b: Pt) -> bool {
    a.distance(b) < 1e-9
}

/// The figures of path data that is known to be right.
fn figures(data: &str) -> Vec<Fig> {
    parse(data).unwrap()
}

fn ends(figure: &Fig) -> Vec<(f64, f64)> {
    figure.corners().map(|pt| (pt.x, pt.y)).collect()
}

#[test]
fn lines_absolute_and_relative() {
    let figs = figures("M4 12 L9 17 l11 -11 H2 v3 h1 V1");
    assert_eq!(figs.len(), 1);
    assert!(!figs[0].closed);
    assert_eq!(
        ends(&figs[0]),
        [
            (4.0, 12.0),
            (9.0, 17.0),
            (20.0, 6.0),
            (2.0, 6.0),
            (2.0, 9.0),
            (3.0, 9.0),
            (3.0, 1.0)
        ]
    );
}

#[test]
fn numbers_may_touch_each_other() {
    let figs = figures("M.5.5l1-2,3e0+4-1.5e-1.25");
    assert_eq!(
        ends(&figs[0]),
        [(0.5, 0.5), (1.5, -1.5), (4.5, 2.5), (4.35, 2.75)]
    );
}

#[test]
fn numbers_after_a_move_are_lines() {
    let figs = figures("M1 1 2 2 3 1m1 1 1 0");
    assert_eq!(figs.len(), 2);
    assert_eq!(ends(&figs[0]), [(1.0, 1.0), (2.0, 2.0), (3.0, 1.0)]);
    assert_eq!(ends(&figs[1]), [(4.0, 2.0), (5.0, 2.0)]);
}

#[test]
fn closing_returns_to_the_start_and_drawing_goes_on_from_there() {
    let figs = figures("M2 2h4v4H2zl-1 -1M9 9h1V8L9 9Z");
    assert_eq!(figs.len(), 3);
    assert!(figs[0].closed);
    assert_eq!(
        ends(&figs[0]),
        [(2.0, 2.0), (6.0, 2.0), (6.0, 6.0), (2.0, 6.0)]
    );
    assert!(!figs[1].closed);
    assert_eq!(ends(&figs[1]), [(2.0, 2.0), (1.0, 1.0)]);
    // A side drawn back to the start by hand is the closing line.
    assert!(figs[2].closed);
    assert_eq!(ends(&figs[2]), [(9.0, 9.0), (10.0, 9.0), (10.0, 8.0)]);
}

#[test]
fn cubic_curves_and_their_mirrored_form() {
    let figs = figures("M0 0C1 2 3 4 5 5S9 8 10 10s1 1 2 2");
    let segs = &figs[0].segs;
    assert_eq!(
        segs[0],
        Seg::Curve(Pt::new(1.0, 2.0), Pt::new(3.0, 4.0), Pt::new(5.0, 5.0))
    );
    // The first control point mirrors the second one of the curve before.
    assert_eq!(
        segs[1],
        Seg::Curve(Pt::new(7.0, 6.0), Pt::new(9.0, 8.0), Pt::new(10.0, 10.0))
    );
    assert_eq!(
        segs[2],
        Seg::Curve(
            Pt::new(11.0, 12.0),
            Pt::new(11.0, 11.0),
            Pt::new(12.0, 12.0)
        )
    );
}

#[test]
fn a_mirrored_curve_after_a_line_starts_straight() {
    let figs = figures("M0 0L4 0S6 2 6 4");
    assert_eq!(
        figs[0].segs[1],
        Seg::Curve(Pt::new(4.0, 0.0), Pt::new(6.0, 2.0), Pt::new(6.0, 4.0))
    );
}

#[test]
fn quadratic_curves_become_cubic_ones() {
    let figs = figures("M0 0Q6 0 6 6T12 12t0 6");
    let Seg::Curve(first, second, end) = figs[0].segs[0] else {
        panic!("a curve is expected");
    };
    assert!(close(first, Pt::new(4.0, 0.0)));
    assert!(close(second, Pt::new(6.0, 2.0)));
    assert!(close(end, Pt::new(6.0, 6.0)));
    // The mirrored control point of the second curve is 6,12.
    let Seg::Curve(first, second, end) = figs[0].segs[1] else {
        panic!("a curve is expected");
    };
    assert!(close(first, Pt::new(6.0, 10.0)));
    assert!(close(second, Pt::new(8.0, 12.0)));
    assert!(close(end, Pt::new(12.0, 12.0)));
    // And that of the third one is 18,12.
    let Seg::Curve(first, _, end) = figs[0].segs[2] else {
        panic!("a curve is expected");
    };
    assert!(close(first, Pt::new(16.0, 12.0)));
    assert!(close(end, Pt::new(12.0, 18.0)));
}

#[test]
fn arcs_become_curves_and_their_flags_may_touch() {
    let figs = figures("M3 12a9 9 0 0118 0A9 9 0 1 1 3 12z");
    assert!(figs[0].closed);
    assert_eq!(figs[0].segs.len(), 4);
    assert!(close(figs[0].segs[1].end(), Pt::new(21.0, 12.0)));
    assert!(close(figs[0].segs[3].end(), Pt::new(3.0, 12.0)));
    for corner in figs[0].corners() {
        assert!((corner.distance(Pt::new(12.0, 12.0)) - 9.0).abs() < 1e-9);
    }
}

#[test]
fn broken_path_data_is_refused() {
    for (data, expected) in [
        ("", "draws nothing"),
        ("L1 1", "must start with a move"),
        ("1 1", "must start with a command"),
        ("M1 1", "not followed by anything"),
        ("M1 1z", "not followed by anything"),
        ("M1 1L2", "a number is expected"),
        ("M1 1L2 x", "a number is expected"),
        ("M1 1B2 2", "B is not a path command"),
        ("z", "nothing to close"),
        ("M1 1L2 2z 3 3", "numbers follow a close"),
        ("M1 1A2 2 0 2 1 4 4", "an arc flag is expected"),
    ] {
        let error = parse(data).unwrap_err();
        assert!(error.contains(expected), "{data:?} gave {error:?}");
    }
}
