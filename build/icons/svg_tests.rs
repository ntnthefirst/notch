use super::*;

const OPEN: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" \
    viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.75\" \
    stroke-linecap=\"round\" stroke-linejoin=\"round\">";

fn drawing(body: &str) -> Result<Drawing, String> {
    read(&format!("{OPEN}\n{body}\n</svg>\n"))
}

#[test]
fn every_supported_element_becomes_figures() {
    let drawing = drawing(
        "<path d=\"M4 12l5 5L20 6\"/>\n<circle cx=\"12\" cy=\"12\" r=\"9\"/>\n\
         <rect x=\"4\" y=\"5\" width=\"16\" height=\"14\" rx=\"3\"/>\n\
         <rect x=\"4\" y=\"5\" width=\"4\" height=\"4\"/>\n\
         <line x1=\"5\" y1=\"12\" x2=\"19\" y2=\"12\"/>\n\
         <polyline points=\"9,6 15,12 9,18\"/>",
    )
    .unwrap();
    assert_eq!(drawing.stroke.len(), 6);
    assert!(drawing.fill.is_empty());
    assert_eq!(drawing.slash, None);
    let closed: Vec<bool> = drawing.stroke.iter().map(|figure| figure.closed).collect();
    assert_eq!(closed, [false, true, true, true, false, false]);
    assert_eq!(drawing.stroke[5].segs.len(), 2);
}

#[test]
fn a_filled_element_is_filled_and_stroked() {
    let drawing = drawing(
        "<circle cx=\"12\" cy=\"12\" r=\"9\" fill=\"currentColor\"/>\n\
         <path d=\"M12 7v5\" fill=\"none\"/>",
    )
    .unwrap();
    assert_eq!(drawing.fill.len(), 1);
    assert_eq!(drawing.stroke.len(), 2);
    assert_eq!(drawing.fill[0], drawing.stroke[0]);
}

#[test]
fn a_filled_shape_with_a_hole_needs_the_even_odd_rule() {
    let hole = "d=\"M4 4h16v16H4zM9 9h6v6H9z\" fill=\"currentColor\"";
    let error = drawing(&format!("<path {hole}/>")).unwrap_err();
    assert!(error.contains("fill-rule=\"evenodd\""), "{error}");
    let drawing = drawing(&format!("<path {hole} fill-rule=\"evenodd\"/>")).unwrap();
    assert_eq!(drawing.fill.len(), 2);
}

#[test]
fn the_slash_is_kept_apart() {
    let drawing = drawing(
        "<path d=\"M12 4v10\"/>\n\
         <line class=\"slash\" x1=\"4\" y1=\"4\" x2=\"20\" y2=\"20\"/>",
    )
    .unwrap();
    assert_eq!(drawing.stroke.len(), 1);
    assert_eq!(
        drawing.slash,
        Some((Pt::new(4.0, 4.0), Pt::new(20.0, 20.0)))
    );
}

#[test]
fn curves_are_cut_where_they_turn() {
    let drawing = drawing("<path d=\"M5.636 18.364A9 9 0 1 1 18.364 18.364\"/>").unwrap();
    assert_eq!(drawing.stroke[0].segs.len(), 6);
}

#[test]
fn the_root_has_to_be_exactly_the_agreed_one() {
    let body = "<path d=\"M4 12h16\"/>";
    for (root, close, expected) in [
        (
            OPEN.replace("1.75", "2"),
            "svg",
            "the root must have stroke-width=\"1.75\"",
        ),
        (
            OPEN.replace(" fill=\"none\"", ""),
            "svg",
            "the root must have fill=\"none\"",
        ),
        (
            OPEN.replace("<svg ", "<svg id=\"a\" "),
            "svg",
            "the root may not have id",
        ),
        (
            OPEN.replace("<svg ", "<g "),
            "g",
            "the root is <g>, not <svg>",
        ),
    ] {
        let error = read(&format!("{root}{body}</{close}>")).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
}

/// Every body is refused, with a message that holds what stands beside it.
fn refused(cases: &[(&str, &str)]) {
    for (body, expected) in cases {
        let error = drawing(body).unwrap_err();
        assert!(error.contains(expected), "{body:?} gave {error:?}");
    }
}

#[test]
fn what_the_family_does_not_use_is_refused() {
    refused(&[
        ("", "the drawing is empty"),
        (
            "<g><path d=\"M4 4h4\"/></g>",
            "line 2: <g> is not supported",
        ),
        (
            "<ellipse cx=\"12\" cy=\"12\" rx=\"4\" ry=\"2\"/>",
            "<ellipse> is not supported",
        ),
        (
            "<path d=\"M4 4h4\" transform=\"scale(2)\"/>",
            "transform is not supported on <path>",
        ),
        (
            "<path d=\"M4 4h4\" stroke=\"none\"/>",
            "stroke is not supported on <path>",
        ),
        (
            "<path d=\"M4 4h4\" stroke-width=\"1\"/>",
            "stroke-width is not supported",
        ),
        (
            "<path d=\"M4 4h4\" fill=\"#fff\"/>",
            "fill=\"#fff\" is not supported",
        ),
        (
            "<path d=\"M4 4h4v4\" fill=\"currentColor\"/>",
            "a filled <path> must be closed",
        ),
        (
            "<path d=\"M4 4h4\" fill-rule=\"evenodd\"/>",
            "fill-rule is only supported",
        ),
        (
            "<path d=\"M4 4h4\" class=\"thin\"/>",
            "class=\"thin\" is not supported",
        ),
        ("<path d=\"M4 4h4\" class=\"slash\"/>", "the slash must be"),
        (
            "<path d=\"M4 4h4\"><title/></path>",
            "<path> may not contain elements",
        ),
    ]);
}

#[test]
fn a_shape_that_is_not_complete_is_refused() {
    refused(&[
        ("<path/>", "<path> has no d"),
        ("<path d=\"M4 4x\"/>", "line 2: x is not a path command"),
        ("<circle cx=\"12\" cy=\"12\"/>", "<circle> has no r"),
        (
            "<circle cx=\"12\" cy=\"12\" r=\"0\"/>",
            "r must be larger than zero",
        ),
        (
            "<circle cx=\"12\" cy=\"a\" r=\"2\"/>",
            "cy=\"a\" is not a number",
        ),
        ("<line x1=\"4\" y1=\"4\" x2=\"8\"/>", "<line> has no y2"),
        ("<polyline points=\"4,4 8\"/>", "at least two pairs"),
        (
            "<polyline points=\"4,4 8,b\"/>",
            "\"b\" in points is not a number",
        ),
    ]);
}

#[test]
fn a_drawing_has_to_stay_inside_the_grid() {
    for body in [
        "<path d=\"M4 12h20\"/>",
        "<line x1=\"0.5\" y1=\"12\" x2=\"12\" y2=\"12\"/>",
        // The ends are inside, the curve between them is not.
        "<path d=\"M4 4C4 -8 20 -8 20 4\"/>",
    ] {
        let error = drawing(body).unwrap_err();
        assert!(
            error.contains("outside the grid"),
            "{body:?} gave {error:?}"
        );
    }
    assert!(drawing("<line x1=\"0.875\" y1=\"12\" x2=\"23.125\" y2=\"12\"/>").is_ok());
}

#[test]
fn only_one_slash_is_allowed() {
    let slash = "<line class=\"slash\" x1=\"4\" y1=\"4\" x2=\"20\" y2=\"20\"/>";
    let error = drawing(&format!("<path d=\"M4 4h4\"/>{slash}{slash}")).unwrap_err();
    assert!(error.contains("the slash must be the only"), "{error}");
}
