//! What must hold for every widget: all boxes on the grid, inside the
//! card's padding, and none over another.

use super::*;
use crate::json;
use crate::theme::widgets::{CARD_PADDING, GRID, ROW_DEPTH_MAX};
use crate::widgets::local::checklist;
use crate::widgets::model::Widget;
use crate::widgets::parse::testing::read;

/// A small generator of numbers that look random and are the same on
/// every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % sides
    }
}

fn element(dice: &mut Dice, depth: usize, checks: &mut usize) -> String {
    let long = "A fairly long piece of text that will not fit on one line of a card";
    let label = "A label that is too long for a narrow cell";
    let kinds = if depth < ROW_DEPTH_MAX { 9 } else { 8 };
    match dice.roll(kinds) {
        0 => format!(
            r#"{{"type":"text","text":"{long}","lines":{},"style":"{}"}}"#,
            dice.roll(4) + 1,
            ["body", "caption", "heading"][dice.roll(3)]
        ),
        1 => r#"{"type":"stat","label":"Label","value":"{{a.b | compact}}","unit":"km"}"#.into(),
        2 => r#"{"type":"stat","value":"12"}"#.into(),
        3 => [
            r#"{"type":"progress","value":"{{a.b}}","label":"Label","text":"{{a.b | percent}}"}"#,
            r#"{"type":"progress","value":40,"text":"40%"}"#,
            r#"{"type":"progress","value":40}"#,
        ][dice.roll(3)]
        .into(),
        4 => [
            r#"{"type":"ring","value":"{{a.b}}","text":"{{a.b}}","label":"Label"}"#,
            r#"{"type":"ring","value":3,"max":4}"#,
        ][dice.roll(2)]
        .into(),
        5 => {
            let rows: Vec<String> = (0..=dice.roll(12))
                .map(|_| {
                    *checks += 1;
                    let value = [r#","value":"{{a.b}}""#, ""][dice.roll(2)];
                    format!(r#"{{"label":"{label}","check":"c{checks}"{value}}}"#)
                })
                .collect();
            format!(r#"{{"type":"list","items":[{}]}}"#, rows.join(","))
        }
        6 => [
            r#"{"type":"chart","values":"{{list}}"}"#,
            r#"{"type":"chart","values":[3,1,4,1,5,9,2,6],"kind":"bars"}"#,
            r#"{"type":"chart","values":[1,-1],"min":-2,"max":2}"#,
        ][dice.roll(3)]
        .into(),
        7 => [
            r#"{"type":"button","label":"Open the page","open":"https://example.com/"}"#,
            r#"{"type":"button","label":"Done","action":"done"}"#,
        ][dice.roll(2)]
        .into(),
        _ => {
            let cells: Vec<String> = (0..=dice.roll(4))
                .map(|_| element(dice, depth + 1, checks))
                .collect();
            format!(r#"{{"type":"row","items":[{}]}}"#, cells.join(","))
        }
    }
}

fn random_widget(dice: &mut Dice) -> Widget {
    let mut checks = 0;
    let mut elements = Vec::new();
    // Always something to tick, so the checklist source is valid.
    elements.push(r#"{"type":"list","items":[{"label":"First","check":"c0"}]}"#.to_owned());
    for _ in 0..dice.roll(6) {
        elements.push(element(dice, 0, &mut checks));
    }
    if dice.roll(2) == 0 {
        elements.swap_remove(0);
        elements.push(r#"{"type":"list","items":[{"label":"Last","check":"c0"}]}"#.to_owned());
    }
    let size = ["small", "medium", "large"][dice.roll(3)];
    let text = format!(
        r#"{{"id":"w","title":"A title that is long for a small card","size":"{size}",
            "source":{{"type":"checklist"}},"elements":[{}]}}"#,
        elements.join(",")
    );
    read(&text).unwrap_or_else(|problem| panic!("{problem:?} in {text}"))
}

fn on_grid(value: f32) -> bool {
    value % GRID == 0.0
}

/// Whether `outer` is a shape that holds its own text.
fn holds(outer: &Item, inner: &Item) -> bool {
    matches!(outer, Item::Ring { .. } | Item::Button { .. })
        && matches!(inner, Item::Text(_))
        && outer.rect().contains(&inner.rect())
}

/// The area inside the card's padding.
fn inside(layout: &Layout) -> Rect {
    Rect::new(
        CARD_PADDING,
        CARD_PADDING,
        layout.size.width - 2.0 * CARD_PADDING,
        layout.size.height - 2.0 * CARD_PADDING,
    )
}

/// What must hold for one item by itself.
fn check_item(item: &Item, inside: &Rect, context: &str) {
    let rect = item.rect();
    assert!(
        inside.contains(&rect),
        "outside the card: {item:?} {context}"
    );
    assert!(rect.width > 0.0 && rect.height > 0.0, "{item:?} {context}");
    for value in [rect.x, rect.y, rect.width, rect.height] {
        assert!(on_grid(value), "off the grid: {item:?} {context}");
    }
    match item {
        Item::Text(run) => {
            let lines = f32::from(run.lines);
            assert!(run.lines >= 1, "{item:?}");
            assert!(lines * run.role.line_height() <= rect.height, "{item:?}");
        }
        Item::Bar { fraction, .. } | Item::Ring { fraction, .. } => {
            assert!(fraction.is_none_or(|part| (0.0..=1.0).contains(&part)));
        }
        Item::Line { points, .. } => {
            for point in points {
                assert!(point.x >= rect.x && point.x <= rect.right(), "{item:?}");
                assert!(point.y >= rect.y && point.y <= rect.bottom(), "{item:?}");
            }
        }
        Item::Bars { bars, .. } => {
            for bar in bars {
                assert!(bar.x >= rect.x && bar.right() <= rect.right() + 0.01);
                assert!(bar.y >= rect.y - 0.01 && bar.bottom() <= rect.bottom() + 0.01);
            }
            for pair in bars.windows(2) {
                assert!(pair[0].right() <= pair[1].x + 0.01, "{item:?}");
            }
        }
        Item::Check { .. } | Item::Button { .. } => {}
    }
}

/// What must hold for a whole layout.
fn check(layout: &Layout, context: &str) {
    let inside = inside(layout);
    for item in &layout.items {
        check_item(item, &inside, context);
    }
    for (index, first) in layout.items.iter().enumerate() {
        for second in &layout.items[index + 1..] {
            let apart = !first.rect().overlaps(&second.rect());
            assert!(
                apart || holds(first, second),
                "overlap: {first:?} and {second:?} {context}"
            );
        }
    }
    for (index, hit) in layout.hits.iter().enumerate() {
        assert!(inside.contains(&hit.rect), "{hit:?} {context}");
        for other in &layout.hits[index + 1..] {
            assert!(!hit.rect.overlaps(&other.rect), "{hit:?} {other:?}");
        }
    }
}

#[test]
fn every_layout_stays_on_the_grid_inside_the_card_without_overlap() {
    let data = json::parse(r#"{"a":{"b":1234567.891},"list":[3,1,4,1,5,9,2,6,5,3,5]}"#).unwrap();
    let odd = json::parse(r#"{"a":{"b":"text"},"list":"no list"}"#).unwrap();
    let mut dice = Dice(2027);
    let mut hidden = 0;
    let mut shown = 0;
    for round in 0..400 {
        let widget = random_widget(&mut dice);
        let ticks = if round % 2 == 0 {
            checklist::Ticks::of(&["c0", "c2"])
        } else {
            checklist::Ticks::default()
        };
        for data in [None, Some(&data), Some(&odd)] {
            for lang in Lang::ALL {
                let view = View {
                    data,
                    ticks: &ticks,
                    lang,
                };
                let layout = layout(&widget, &view);
                check(&layout, &format!("in round {round}"));
                hidden += layout.hidden;
                shown += layout.items.len();
            }
        }
    }
    // The generator made both: cards with room and cards without.
    assert!(hidden > 1000, "{hidden}");
    assert!(shown > 10_000, "{shown}");
}

#[test]
fn the_same_widget_and_view_always_give_the_same_layout() {
    let mut dice = Dice(7);
    for _ in 0..20 {
        let widget = random_widget(&mut dice);
        let ticks = checklist::Ticks::default();
        let view = View {
            data: None,
            ticks: &ticks,
            lang: Lang::Nl,
        };
        assert_eq!(layout(&widget, &view), layout(&widget, &view));
    }
}

#[test]
fn a_full_widget_of_every_size_fits() {
    let row = |cell: &str| format!(r#"{{"type":"row","items":[{cell},{cell},{cell},{cell}]}}"#);
    let list = format!(
        r#"{{"type":"list","items":[{}]}}"#,
        [r#"{"label":"x","value":"y"}"#; 12].join(",")
    );
    // A row of rows of lists, then as many texts as a widget may hold.
    let text = r#"{"type":"text","text":"x","lines":4}"#;
    let fullest = format!("{},{}", row(&row(&list)), [text; 11].join(","));
    for size in ["small", "medium", "large"] {
        let text = format!(r#"{{"id":"w","title":"T","size":"{size}","elements":[{fullest}]}}"#);
        let widget = read(&text).unwrap();
        let ticks = checklist::Ticks::default();
        let view = View {
            data: None,
            ticks: &ticks,
            lang: Lang::En,
        };
        let layout = layout(&widget, &view);
        check(&layout, size);
        assert!(layout.hidden > 0);
    }
}
