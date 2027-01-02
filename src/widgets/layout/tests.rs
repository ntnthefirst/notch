use super::*;
use crate::json;
use crate::theme::widgets as theme;
use crate::widgets::model::Widget;
use crate::widgets::parse::testing::read;

pub(super) fn widget(size: &str, source: &str, elements: &str) -> Widget {
    let source = if source.is_empty() {
        String::new()
    } else {
        format!(r#""source":{{"type":"{source}"}},"#)
    };
    read(&format!(
        r#"{{"id":"w","title":"Title","size":"{size}",{source}"elements":[{elements}]}}"#
    ))
    .unwrap()
}

pub(super) fn lay(widget: &Widget, data: Option<&Value>) -> Layout {
    let ticks = Ticks::default();
    let view = View {
        data,
        ticks: &ticks,
        lang: Lang::En,
        fahrenheit: false,
    };
    layout(widget, &view)
}

/// The text runs after the title, as (text, box).
fn texts(layout: &Layout) -> Vec<(&str, Rect)> {
    layout.items[1..]
        .iter()
        .filter_map(|item| match item {
            Item::Text(run) => Some((run.text.as_str(), run.rect)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_card_has_its_size_and_its_title_at_the_top() {
    for (size, width) in [("small", 160.0), ("medium", 328.0), ("large", 496.0)] {
        let widget = widget(size, "", r#"{"type":"text","text":"Hello"}"#);
        let layout = lay(&widget, None);
        assert_eq!(layout.size, Size::new(width, 152.0));
        let Item::Text(title) = &layout.items[0] else {
            panic!("the title comes first");
        };
        assert_eq!(title.text, "Title");
        assert_eq!(title.role, Role::Title);
        assert_eq!(title.rect, Rect::new(12.0, 8.0, width - 24.0, 16.0));
        assert_eq!(
            texts(&layout),
            [("Hello", Rect::new(12.0, 32.0, width - 24.0, 20.0))]
        );
        assert_eq!(layout.hidden, 0);
        assert!(layout.hits.is_empty());
    }
}

#[test]
fn elements_stack_with_a_gap_and_the_rest_is_left_out() {
    let stat = r#"{"type":"stat","label":"L","value":"1"}"#;
    let widget = widget("small", "", &[stat; 5].join(","));
    let layout = lay(&widget, None);
    // A stat is 48 high and the room is 112: two fit, with the gap.
    assert_eq!(
        texts(&layout),
        [
            ("L", Rect::new(12.0, 32.0, 136.0, 16.0)),
            ("1", Rect::new(12.0, 48.0, 136.0, 32.0)),
            ("L", Rect::new(12.0, 88.0, 136.0, 16.0)),
            ("1", Rect::new(12.0, 104.0, 136.0, 32.0)),
        ]
    );
    assert_eq!(layout.hidden, 3);
}

#[test]
fn nothing_jumps_ahead_of_an_element_that_does_not_fit() {
    let widget = widget(
        "small",
        "",
        r#"{"type":"ring","value":1,"label":"a"},{"type":"ring","value":1,"label":"b"},
           {"type":"text","text":"small enough"}"#,
    );
    let layout = lay(&widget, None);
    assert_eq!(layout.hidden, 2);
    assert_eq!(texts(&layout).len(), 1);
}

#[test]
fn a_stat_shows_its_unit_beside_the_value() {
    let widget = widget(
        "small",
        "system",
        r#"{"type":"stat","value":"{{t | fixed:1}}","unit":"km"}"#,
    );
    let data = json::parse(r#"{"t":21.46}"#).unwrap();
    let layout = lay(&widget, Some(&data));
    let Item::Text(value) = &layout.items[1] else {
        panic!("a value expected");
    };
    assert_eq!(value.text, "21.5");
    assert_eq!(value.unit.as_deref(), Some("km"));
    assert_eq!(value.role, Role::Value);
    assert_eq!(value.rect, Rect::new(12.0, 32.0, 136.0, 32.0));
    assert!(!value.missing);

    let waiting = lay(&widget, None);
    let Item::Text(value) = &waiting.items[1] else {
        panic!("a value expected");
    };
    assert_eq!(value.text, "\u{2014}");
    assert!(value.missing);
}

#[test]
fn a_text_gets_its_lines_when_there_is_room() {
    let text = |lines: u8| format!(r#"{{"type":"text","text":"long","lines":{lines}}}"#);
    let alone = lay(&widget("small", "", &text(4)), None);
    let Item::Text(run) = &alone.items[1] else {
        panic!("a text expected");
    };
    assert_eq!((run.lines, run.rect.height), (4, 80.0));

    // A stat of 48 and a gap leave 56: two lines of 20.
    let stat = r#"{"type":"stat","label":"L","value":"1"}"#;
    let shared = lay(&widget("small", "", &format!("{stat},{}", text(4))), None);
    let Some(Item::Text(run)) = shared.items.last() else {
        panic!("a text expected");
    };
    assert_eq!(
        (run.lines, run.rect),
        (2, Rect::new(12.0, 88.0, 136.0, 40.0))
    );
    assert_eq!(shared.hidden, 0);
}

#[test]
fn a_bar_fills_to_its_share() {
    let bar = |value: &str, max: &str| {
        let widget = widget(
            "small",
            "system",
            &format!(r#"{{"type":"progress","value":{value},"max":{max}}}"#),
        );
        let data = json::parse(r#"{"used":30,"text":"x","big":1e9,"low":-4}"#).unwrap();
        match lay(&widget, Some(&data)).items[1] {
            Item::Bar { rect, fraction } => (rect, fraction),
            ref other => panic!("unexpected {other:?}"),
        }
    };
    let track = Rect::new(12.0, 32.0, 136.0, 8.0);
    assert_eq!(bar("25", "100"), (track, Some(0.25)));
    assert_eq!(bar(r#""{{used}}""#, "60"), (track, Some(0.5)));
    assert_eq!(bar(r#""{{big}}""#, "60"), (track, Some(1.0)));
    assert_eq!(bar(r#""{{low}}""#, "60"), (track, Some(0.0)));
    assert_eq!(bar(r#""{{nothing}}""#, "60"), (track, None));
    assert_eq!(bar(r#""{{text}}""#, "60"), (track, None));
}

#[test]
fn a_bar_has_its_label_and_text_on_the_line_above() {
    let both = widget(
        "small",
        "",
        r#"{"type":"progress","value":1,"label":"Disk","text":"63%"}"#,
    );
    let layout = lay(&both, None);
    assert_eq!(
        texts(&layout),
        [
            ("Disk", Rect::new(12.0, 32.0, 80.0, 16.0)),
            ("63%", Rect::new(96.0, 32.0, 52.0, 16.0)),
        ]
    );
    assert_eq!(layout.items[3].rect(), Rect::new(12.0, 52.0, 136.0, 8.0));

    let only_text = widget("small", "", r#"{"type":"progress","value":1,"text":"63%"}"#);
    let layout = lay(&only_text, None);
    let Item::Text(run) = &layout.items[1] else {
        panic!("a text expected");
    };
    assert_eq!((run.rect.width, run.align), (136.0, Align::End));
}

#[test]
fn a_ring_sits_in_the_middle_with_its_text_inside() {
    let widget = widget(
        "small",
        "",
        r#"{"type":"ring","value":3,"max":4,"text":"75%","label":"Done"}"#,
    );
    let layout = lay(&widget, None);
    assert_eq!(
        layout.items[1],
        Item::Ring {
            rect: Rect::new(56.0, 32.0, 48.0, 48.0),
            stroke: theme::RING_STROKE,
            fraction: Some(0.75),
        }
    );
    assert_eq!(
        texts(&layout),
        [
            ("75%", Rect::new(64.0, 48.0, 32.0, 16.0)),
            ("Done", Rect::new(12.0, 84.0, 136.0, 16.0)),
        ]
    );
    assert!(layout.items[1].rect().contains(&layout.items[2].rect()));
}

#[test]
fn a_list_shows_the_rows_that_fit() {
    let items: Vec<String> = (1..=8)
        .map(|n| format!(r#"{{"label":"Item {n}","value":"{n}"}}"#))
        .collect();
    let widget = widget(
        "small",
        "",
        &format!(r#"{{"type":"list","items":[{}]}}"#, items.join(",")),
    );
    let layout = lay(&widget, None);
    let texts = texts(&layout);
    // Five rows of 20 fit in 112.
    assert_eq!(texts.len(), 10);
    assert_eq!(layout.hidden, 3);
    assert_eq!(texts[0], ("1", Rect::new(96.0, 32.0, 52.0, 20.0)));
    assert_eq!(texts[1], ("Item 1", Rect::new(12.0, 32.0, 80.0, 20.0)));
    assert_eq!(texts[9], ("Item 5", Rect::new(12.0, 112.0, 80.0, 20.0)));
}

#[test]
fn a_checklist_row_can_be_ticked_anywhere_on_the_row() {
    let widget = widget(
        "small",
        "checklist",
        r#"{"type":"list","items":[{"label":"Milk","check":"milk"},
                                    {"label":"Bread","check":"bread"},{"label":"Note"}]}"#,
    );
    let ticks = Ticks::of(&["bread"]);
    let view = View {
        data: None,
        ticks: &ticks,
        lang: Lang::En,
        fahrenheit: false,
    };
    let layout = layout(&widget, &view);
    let checks: Vec<_> = layout
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Check { rect, ticked } => Some((*rect, *ticked)),
            _ => None,
        })
        .collect();
    assert_eq!(
        checks,
        [
            (Rect::new(12.0, 36.0, 16.0, 16.0), false),
            (Rect::new(12.0, 60.0, 16.0, 16.0), true),
        ]
    );
    assert_eq!(
        layout.hits,
        [
            Hit {
                rect: Rect::new(12.0, 32.0, 136.0, 24.0),
                action: HitAction::Toggle("milk".to_owned()),
            },
            Hit {
                rect: Rect::new(12.0, 56.0, 136.0, 24.0),
                action: HitAction::Toggle("bread".to_owned()),
            },
        ]
    );
    let texts = texts(&layout);
    assert_eq!(texts[0], ("Milk", Rect::new(32.0, 32.0, 116.0, 24.0)));
    assert_eq!(texts[2], ("Note", Rect::new(12.0, 80.0, 136.0, 24.0)));
}

#[test]
fn a_button_is_a_hit_area_with_its_label_inside() {
    let widget = widget(
        "small",
        "",
        r#"{"type":"button","label":"Open","open":"https://example.com/a"},
           {"type":"button","label":"Done","action":"mark_done"}"#,
    );
    let layout = lay(&widget, None);
    let first = Rect::new(12.0, 32.0, 136.0, 28.0);
    let second = Rect::new(12.0, 68.0, 136.0, 28.0);
    assert_eq!(layout.items[1], Item::Button { rect: first });
    assert_eq!(
        texts(&layout),
        [
            ("Open", Rect::new(20.0, 36.0, 120.0, 20.0)),
            ("Done", Rect::new(20.0, 72.0, 120.0, 20.0)),
        ]
    );
    assert_eq!(layout.hits.len(), 2);
    assert_eq!(layout.hits[0].rect, first);
    let HitAction::Open(link) = &layout.hits[0].action else {
        panic!("a link expected");
    };
    assert_eq!(link.as_str(), "https://example.com/a");
    assert_eq!(
        layout.hits[1],
        Hit {
            rect: second,
            action: HitAction::Report("mark_done".to_owned()),
        }
    );
}

#[test]
fn a_row_gives_its_cells_the_same_width() {
    let ring = r#"{"type":"ring","value":1,"label":"x"}"#;
    let three = widget(
        "medium",
        "",
        &format!(r#"{{"type":"row","items":[{ring},{ring},{ring}]}}"#),
    );
    let layout = lay(&three, None);
    let rings: Vec<Rect> = layout
        .items
        .iter()
        .filter(|item| matches!(item, Item::Ring { .. }))
        .map(Item::rect)
        .collect();
    // 304 wide: three cells of 96 with gaps of 8, the ring in the middle.
    assert_eq!(
        rings,
        [
            Rect::new(36.0, 32.0, 48.0, 48.0),
            Rect::new(140.0, 32.0, 48.0, 48.0),
            Rect::new(244.0, 32.0, 48.0, 48.0),
        ]
    );
    assert_eq!(layout.hidden, 0);
}

#[test]
fn cells_that_would_be_too_narrow_are_left_out() {
    let stat = r#"{"type":"stat","value":"1"}"#;
    let four = widget(
        "small",
        "",
        &format!(r#"{{"type":"row","items":[{stat},{stat},{stat},{stat}]}}"#),
    );
    let layout = lay(&four, None);
    assert_eq!(
        texts(&layout),
        [
            ("1", Rect::new(12.0, 32.0, 64.0, 32.0)),
            ("1", Rect::new(84.0, 32.0, 64.0, 32.0)),
        ]
    );
    assert_eq!(layout.hidden, 2);
}

#[test]
fn a_place_may_ask_for_larger_lines_and_keep_room_below() {
    let text = r#"{"type":"text","text":"a"}"#;
    let widget = widget("small", "", &[text; 4].join(","));
    let ticks = Ticks::default();
    let view = View {
        data: None,
        ticks: &ticks,
        lang: Lang::En,
        fahrenheit: false,
    };
    let usual = layout(&widget, &view);
    assert_eq!((texts(&usual).len(), usual.hidden), (4, 0));
    let room = Room {
        frame: 1.25,
        name: 1.5,
        reserved: 40.0,
    };
    let large = layout_in(&widget, &view, room);
    assert_eq!((texts(&large).len(), large.hidden), (1, 3));
    // The title grows as a frame does, the text as a name does.
    assert_eq!(large.items[0].rect().height, 20.0);
    assert_eq!(texts(&large)[0].1, Rect::new(12.0, 36.0, 136.0, 32.0));
}
