use super::*;

fn p(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

#[test]
fn absolute_lines_make_one_outline() {
    let outlines = parse("M 1 2 L 5 2 L 5 6 Z").unwrap();
    assert_eq!(
        outlines,
        [Outline {
            start: p(1.0, 2.0),
            steps: vec![Step::Line(p(5.0, 2.0)), Step::Line(p(5.0, 6.0))],
        }]
    );
}

#[test]
fn relative_commands_move_from_the_current_point() {
    let outlines = parse("m 1 1 l 2 0 v 3 h -2 z").unwrap();
    assert_eq!(
        outlines[0].steps,
        [
            Step::Line(p(3.0, 1.0)),
            Step::Line(p(3.0, 4.0)),
            Step::Line(p(1.0, 4.0)),
        ]
    );
}

#[test]
fn horizontal_and_vertical_lines_keep_the_other_coordinate() {
    let outlines = parse("M2 3H8V9H2Z").unwrap();
    assert_eq!(
        outlines[0].steps,
        [
            Step::Line(p(8.0, 3.0)),
            Step::Line(p(8.0, 9.0)),
            Step::Line(p(2.0, 9.0)),
        ]
    );
}

#[test]
fn more_numbers_repeat_the_command_and_a_move_goes_on_as_lines() {
    let outlines = parse("M 0 0 4 0 4 4 L 2 6 0 4").unwrap();
    assert_eq!(outlines[0].start, p(0.0, 0.0));
    assert_eq!(
        outlines[0].steps,
        [
            Step::Line(p(4.0, 0.0)),
            Step::Line(p(4.0, 4.0)),
            Step::Line(p(2.0, 6.0)),
            Step::Line(p(0.0, 4.0)),
        ]
    );
}

#[test]
fn curves_take_two_control_points_and_an_end() {
    let outlines = parse("M0,0 C1,0 2,1 2,2 c0,1 -1,2 -2,2").unwrap();
    assert_eq!(
        outlines[0].steps,
        [
            Step::Curve(p(1.0, 0.0), p(2.0, 1.0), p(2.0, 2.0)),
            Step::Curve(p(2.0, 3.0), p(1.0, 4.0), p(0.0, 4.0)),
        ]
    );
}

#[test]
fn numbers_may_run_together() {
    let outlines = parse("M.5.5L-1-2 1e1-.5 3+4").unwrap();
    assert_eq!(outlines[0].start, p(0.5, 0.5));
    assert_eq!(
        outlines[0].steps,
        [
            Step::Line(p(-1.0, -2.0)),
            Step::Line(p(10.0, -0.5)),
            Step::Line(p(3.0, 4.0)),
        ]
    );
}

#[test]
fn every_move_starts_a_new_outline() {
    let outlines = parse("M0 0H4V4Z M1 1V3H3Z").unwrap();
    assert_eq!(outlines.len(), 2);
    assert_eq!(outlines[1].start, p(1.0, 1.0));
}

#[test]
fn drawing_on_after_a_close_starts_where_the_outline_started() {
    let outlines = parse("M2 2H6V6Z h-2 v-2").unwrap();
    assert_eq!(outlines.len(), 2);
    assert_eq!(outlines[1].start, p(2.0, 2.0));
    assert_eq!(
        outlines[1].steps,
        [Step::Line(p(0.0, 2.0)), Step::Line(p(0.0, 0.0))]
    );
}

#[test]
fn a_move_that_draws_nothing_leaves_no_outline() {
    assert!(parse("M1 1 M2 2 Z").unwrap().is_empty());
    assert!(parse("").unwrap().is_empty());
}

#[test]
fn an_arc_becomes_curves_that_end_where_it_says() {
    let outlines = parse("M0 5 A5 5 0 0 1 5 0 a5 5 0 115 5").unwrap();
    let steps = &outlines[0].steps;
    assert_eq!(steps.len(), 4);
    assert_eq!(steps[0].end(), p(5.0, 0.0));
    assert_eq!(steps[3].end(), p(10.0, 5.0));
    assert!(steps.iter().all(|step| matches!(step, Step::Curve(..))));
}

#[test]
fn what_is_not_supported_is_refused_by_name() {
    for (data, part) in [
        ("M0 0 Q1 1 2 2", "Q"),
        ("M0 0 S1 1 2 2", "S"),
        ("M0 0 T2 2", "T"),
        ("L1 1", "must start with M"),
        ("M0 0 L1", "expected a number"),
        ("M0 0 L1 x", "expected a number"),
        ("M0 0 Z 1 2", "after Z"),
        ("M0 0 A5 5 0 2 1 5 5", "arc flag"),
        ("3 4", "expected a path command"),
        ("M0 0 L1e99 0", "too large"),
    ] {
        let error = parse(data).unwrap_err().to_string();
        assert!(error.contains(part), "{data}: {error}");
    }
}
