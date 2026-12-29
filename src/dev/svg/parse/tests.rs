use super::*;
use crate::geometry::Step;

fn svg(body: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">{body}</svg>"#)
}

fn error(text: &str) -> String {
    parse(text).unwrap_err().to_string()
}

#[test]
fn the_view_box_gives_the_origin_and_the_size() {
    let drawing = parse(r#"<svg viewBox="-2 4, 32 16" width="64" height="32"></svg>"#).unwrap();
    assert_eq!(drawing.origin, Point::new(-2.0, 4.0));
    assert_eq!(drawing.size, Size::new(32.0, 16.0));
    assert!(drawing.shapes.is_empty());
}

#[test]
fn a_path_becomes_a_shape_with_its_fill() {
    let drawing = parse(&svg(r##"<path d="M0 0H4V4Z" fill="#0a84ff"/>"##)).unwrap();
    assert_eq!(drawing.shapes.len(), 1);
    let shape = &drawing.shapes[0];
    assert_eq!(shape.fill, Fill::Solid(Color::rgb(0x0a, 0x84, 0xff)));
    assert_eq!(shape.rule, FillRule::NonZero);
    assert_eq!(shape.opacity, 1.0);
    assert_eq!(shape.outlines[0].steps.len(), 2);
    assert_eq!(shape.outlines[0].steps[0], Step::Line(Point::new(4.0, 0.0)));
}

#[test]
fn short_colours_double_each_digit() {
    let drawing = parse(&svg(r##"<path d="M0 0H4V4Z" fill="#f08"/>"##)).unwrap();
    assert_eq!(
        drawing.shapes[0].fill,
        Fill::Solid(Color::rgb(0xff, 0x00, 0x88))
    );
}

#[test]
fn the_fill_rule_and_the_opacity_are_read() {
    let body = r##"<path d="M0 0H4V4Z" fill="#000" fill-rule="evenodd" fill-opacity="0.25"/>"##;
    let drawing = parse(&svg(body)).unwrap();
    assert_eq!(drawing.shapes[0].rule, FillRule::EvenOdd);
    assert_eq!(drawing.shapes[0].opacity, 0.25);
}

#[test]
fn current_colour_is_left_to_whoever_draws() {
    let drawing = parse(&svg(r#"<path d="M0 0H4V4Z" fill="currentColor"/>"#)).unwrap();
    assert_eq!(drawing.shapes[0].fill, Fill::Ink);
}

#[test]
fn a_path_without_a_fill_draws_nothing() {
    let drawing = parse(&svg(r#"<path d="M0 0H4V4Z" fill="none"/>"#)).unwrap();
    assert!(drawing.shapes.is_empty());
}

#[test]
fn a_gradient_is_found_by_its_id() {
    let body = r##"
        <defs>
          <linearGradient id="sky" gradientUnits="userSpaceOnUse" x1="0" y1="2" x2="0" y2="14">
            <stop offset="0" stop-color="#fff"/>
            <stop offset="1" stop-color="#000" stop-opacity="0.5"/>
          </linearGradient>
        </defs>
        <path d="M0 0H4V4Z" fill="url(#sky)"/>"##;
    let drawing = parse(&svg(body)).unwrap();
    let Fill::Linear(gradient) = &drawing.shapes[0].fill else {
        panic!("not a gradient");
    };
    assert_eq!(gradient.from, Point::new(0.0, 2.0));
    assert_eq!(gradient.to, Point::new(0.0, 14.0));
    assert_eq!(gradient.stops.len(), 2);
    assert_eq!(gradient.stops[0].color, Color::rgb(255, 255, 255));
    assert_eq!(gradient.stops[1].offset, 1.0);
    assert_eq!(gradient.stops[1].color.a, 0.5);
}

#[test]
fn shapes_keep_the_order_of_the_file() {
    let body = r##"<path d="M0 0H4V4Z" fill="#111"/><path d="M0 0H4V4Z" fill="#222"/>"##;
    let drawing = parse(&svg(body)).unwrap();
    assert_eq!(drawing.shapes[0].fill, Fill::Solid(Color::rgb(17, 17, 17)));
    assert_eq!(drawing.shapes[1].fill, Fill::Solid(Color::rgb(34, 34, 34)));
}

#[test]
fn what_is_not_supported_is_refused_by_name() {
    for (body, part) in [
        (r#"<rect width="4" height="4"/>"#, "<rect> is not supported"),
        (r##"<g><path d="M0 0H4V4Z" fill="#000"/></g>"##, "<g>"),
        (
            r##"<path d="M0 0H4V4Z" fill="#000" stroke="#fff"/>"##,
            "stroke",
        ),
        (r#"<path d="M0 0H4V4Z" fill="red"/>"#, "red is not a colour"),
        (
            r##"<path d="M0 0H4V4Z" fill="#12"/>"##,
            "#12 is not a colour",
        ),
        (r##"<path d="M0 0H4V4Z" fill="#+12"/>"##, "not a colour"),
        (r#"<path d="M0 0H4V4Z"/>"#, "<path> has no fill"),
        (r##"<path fill="#000"/>"##, "<path> has no d"),
        (
            r##"<path d="M0 0H4V4Z" fill="#000" fill-rule="odd"/>"##,
            "fill-rule odd",
        ),
        (
            r##"<path d="M0 0H4V4Z" fill="#000" fill-opacity="2"/>"##,
            "between 0 and 1",
        ),
        (
            r#"<path d="M0 0H4V4Z" fill="url(#none)"/>"#,
            "gradient none",
        ),
        (
            r##"<stop offset="0" stop-color="#000"/>"##,
            "outside a gradient",
        ),
        (
            r#"<linearGradient id="g" x1="0" y1="0" x2="1" y2="1"></linearGradient>"#,
            "gradientUnits",
        ),
    ] {
        let message = error(&svg(body));
        assert!(message.contains(part), "{body}: {message}");
    }
}

#[test]
fn a_file_without_a_usable_view_box_is_refused() {
    assert!(error("<path d='' fill='none'/>").contains("no <svg>"));
    assert!(error("<svg></svg>").contains("no viewBox"));
    assert!(error(r#"<svg viewBox="0 0 16"></svg>"#).contains("four numbers"));
    assert!(error(r#"<svg viewBox="0 0 0 16"></svg>"#).contains("four numbers"));
    assert!(error(r#"<svg viewBox="0 0 a 16"></svg>"#).contains("not a number"));
}
