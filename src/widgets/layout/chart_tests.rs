//! Charts: the room they take, and the line or the bars inside it.

use super::tests::{lay, widget};
use super::*;
use crate::json;
use crate::theme::widgets as theme;

#[test]
fn a_chart_takes_the_room_that_is_left() {
    let chart = r#"{"type":"chart","values":[0,5,10]}"#;
    let alone = lay(&widget("small", "", chart), None);
    assert_eq!(alone.items[1].rect(), Rect::new(12.0, 32.0, 136.0, 96.0));

    let stat = r#"{"type":"stat","label":"L","value":"1"}"#;
    let shared = lay(&widget("small", "", &format!("{stat},{chart}")), None);
    assert_eq!(shared.items[3].rect(), Rect::new(12.0, 88.0, 136.0, 56.0));

    let two = lay(&widget("small", "", &format!("{chart},{chart}")), None);
    assert_eq!(two.items[1].rect(), Rect::new(12.0, 32.0, 136.0, 52.0));
    assert_eq!(two.items[2].rect(), Rect::new(12.0, 92.0, 136.0, 52.0));
}

#[test]
fn a_line_runs_from_edge_to_edge_on_its_scale() {
    let line = |chart: &str, data: Option<&Value>| {
        let widget = widget("small", "system", chart);
        match &lay(&widget, data).items[1] {
            Item::Line { points, .. } => points.clone(),
            other => panic!("unexpected {other:?}"),
        }
    };
    // The box is 136 by 96, from (12, 32).
    assert_eq!(
        line(r#"{"type":"chart","values":[0,5,10]}"#, None),
        [
            Point::new(12.0, 128.0),
            Point::new(80.0, 80.0),
            Point::new(148.0, 32.0)
        ]
    );
    assert_eq!(
        line(r#"{"type":"chart","values":[5,50],"min":0,"max":10}"#, None),
        [Point::new(12.0, 80.0), Point::new(148.0, 32.0)]
    );
    assert_eq!(
        line(r#"{"type":"chart","values":[7]}"#, None),
        [Point::new(80.0, 80.0)]
    );
    assert_eq!(
        line(r#"{"type":"chart","values":[3,3]}"#, None),
        [Point::new(12.0, 80.0), Point::new(148.0, 80.0)]
    );

    let data = json::parse(r#"{"h":[0,"x",null,10,1e300],"n":5}"#).unwrap();
    let from_data = r#"{"type":"chart","values":"{{h}}"}"#;
    assert_eq!(
        line(from_data, Some(&data)),
        [Point::new(12.0, 128.0), Point::new(148.0, 32.0)]
    );
    assert!(line(from_data, None).is_empty());
    assert!(line(r#"{"type":"chart","values":"{{n}}"}"#, Some(&data)).is_empty());
    assert!(line(r#"{"type":"chart","values":"{{gone}}"}"#, Some(&data)).is_empty());
}

#[test]
fn bars_stand_on_zero_side_by_side() {
    let bars = |values: &str| {
        let chart = format!(r#"{{"type":"chart","kind":"bars","values":[{values}]}}"#);
        match &lay(&widget("small", "", &chart), None).items[1] {
            Item::Bars { bars, .. } => bars.clone(),
            other => panic!("unexpected {other:?}"),
        }
    };
    assert_eq!(
        bars("5,10"),
        [
            Rect::new(12.0, 80.0, 66.0, 48.0),
            Rect::new(80.0, 32.0, 66.0, 96.0)
        ]
    );
    let many = vec!["1"; theme::CHART_POINTS_MAX].join(",");
    let many = bars(&many);
    // 120 numbers in 136 px: no more bars than fit at their thinnest.
    assert_eq!(many.len(), 68);
    assert!(many.iter().all(|bar| bar.width == 2.0));
    assert_eq!(many[67].right(), 148.0);
}
