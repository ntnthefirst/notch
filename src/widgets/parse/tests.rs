use super::testing::{element, problem, read, with};
use super::*;
use crate::theme::clock::SECOND_MS;
use crate::widgets::model::{Amount, ButtonAction, ChartKind, Element, Series, TextStyle};
use crate::widgets::template::TemplateError;

#[test]
fn the_smallest_widget_gets_the_defaults() {
    let widget =
        read(r#"{"id":"hello","title":"Hello","elements":[{"type":"text","text":"Hi"}]}"#).unwrap();
    assert_eq!(widget.id.as_str(), "hello");
    assert_eq!(widget.title.render(None, Lang::En).text, "Hello");
    assert_eq!(widget.size, Size::Small);
    assert_eq!(widget.accent, Accent::Blue);
    assert!(widget.params.is_empty());
    assert_eq!(widget.source, None);
    assert_eq!(widget.refresh_ms, None);
    let [Element::Text(text)] = widget.elements.as_slice() else {
        panic!("one text element expected");
    };
    assert_eq!(text.style, TextStyle::Body);
    assert_eq!(text.lines, 1);
}

/// A widget that uses every field and every kind of element once.
const EVERYTHING: &str = r#"{
    "$schema": "https://example.com/widget.schema.json",
    "version": 1,
    "id": "all-of-it",
    "title": "Alles in {{param.place}}",
    "size": "large",
    "accent": "purple",
    "refresh": 600,
    "params": {"place": "Gent"},
    "source": {"type": "https", "url": "https://api.example.com/{{param.place}}"},
    "elements": [
        {"type": "text", "text": "{{summary}}", "style": "caption", "lines": 3},
        {"type": "stat", "label": "Nu", "value": "{{now | fixed:1}}", "unit": "km"},
        {"type": "progress", "label": "Dag", "text": "{{day | percent}}",
         "value": "{{day}}", "max": 1},
        {"type": "ring", "label": "Doel", "text": "7", "value": 7, "max": 10},
        {"type": "list", "items": [{"label": "Een", "value": "{{one}}"}, {"label": "Twee"}]},
        {"type": "chart", "values": "{{hours}}", "kind": "bars", "min": 0, "max": 40},
        {"type": "chart", "values": [1, 2.5, -3]},
        {"type": "row", "items": [
            {"type": "button", "label": "Open", "open": "https://example.com/{{param.place}}#top"},
            {"type": "button", "label": "Klaar", "action": "mark_done"}
        ]}
    ]
}"#;

#[test]
fn every_field_of_a_widget_is_read() {
    let widget = read(EVERYTHING).unwrap();
    assert_eq!(widget.id.as_str(), "all-of-it");
    assert_eq!(widget.size, Size::Large);
    assert_eq!(widget.accent, Accent::Purple);
    assert_eq!(widget.refresh_ms, Some(600 * SECOND_MS));
    assert_eq!(widget.title.render(None, Lang::Nl).text, "Alles in Gent");
    assert_eq!(widget.params.get("place"), Some("Gent"));
    let Some(Source::Https(url)) = &widget.source else {
        panic!("an https source expected");
    };
    assert_eq!(url.as_str(), "https://api.example.com/Gent");
    assert_eq!(widget.elements.len(), 8);
}

#[test]
fn every_kind_of_element_is_read() {
    let widget = read(EVERYTHING).unwrap();
    let [
        Element::Text(text),
        Element::Stat(stat),
        Element::Progress(progress),
        Element::Ring(ring),
        Element::List(list),
        Element::Chart(bars),
        Element::Chart(line),
        Element::Row(row),
    ] = widget.elements.as_slice()
    else {
        panic!("eight elements expected, in order");
    };
    assert_eq!((text.style, text.lines), (TextStyle::Caption, 3));
    assert!(stat.label.is_some() && stat.unit.is_some());
    assert_eq!(progress.value, Amount::Path("day".to_owned()));
    assert_eq!(progress.max, 1.0);
    assert_eq!((&ring.value, ring.max), (&Amount::Fixed(7.0), 10.0));
    assert_eq!(list.items.len(), 2);
    assert!(list.items[0].value.is_some() && list.items[1].value.is_none());
    assert_eq!(bars.values, Series::Path("hours".to_owned()));
    assert_eq!(
        (bars.kind, bars.min, bars.max),
        (ChartKind::Bars, Some(0.0), Some(40.0))
    );
    assert_eq!(line.values, Series::Fixed(vec![1.0, 2.5, -3.0]));
    assert_eq!(
        (line.kind, line.min, line.max),
        (ChartKind::Line, None, None)
    );
    let [Element::Button(open), Element::Button(done)] = row.items.as_slice() else {
        panic!("two buttons expected");
    };
    let ButtonAction::Open(link) = &open.action else {
        panic!("a link expected");
    };
    assert_eq!(link.as_str(), "https://example.com/Gent#top");
    assert_eq!(done.action, ButtonAction::Report("mark_done".to_owned()));
}

#[test]
fn every_size_and_accent_has_a_name() {
    for (name, size) in SIZES {
        let widget = read(&with(&format!(r#""size":"{name}""#))).unwrap();
        assert_eq!(widget.size, size);
    }
    assert_eq!(ACCENTS.len(), Accent::ALL.len());
    for (name, accent) in ACCENTS {
        let widget = read(&with(&format!(r#""accent":"{name}""#))).unwrap();
        assert_eq!(widget.accent, accent);
    }
    assert_eq!(
        problem(&with(r#""size":"huge""#)),
        (
            "size".to_owned(),
            Reason::OneOf(vec!["small", "medium", "large"])
        )
    );
    for colour in [
        "#ff0000",
        "rgb(255,0,0)",
        "white",
        "Blue",
        "transparent",
        "",
    ] {
        let (path, reason) = problem(&with(&format!(r#""accent":"{colour}""#)));
        assert_eq!(path, "accent", "{colour}");
        assert!(matches!(reason, Reason::OneOf(_)), "{colour}");
    }
    assert!(matches!(
        problem(&with(r#""accent":16711680"#)).1,
        Reason::OneOf(_)
    ));
}

/// A widget without a source that holds only this element.
fn bare(element: &str) -> String {
    format!(r#"{{"id":"w","title":"T","elements":[{element}]}}"#)
}

#[test]
fn what_a_widget_must_have_is_reported_when_it_is_not_there() {
    let text = r#"{"type":"text","text":"x"}"#;
    let cases = [
        (format!(r#"{{"title":"T","elements":[{text}]}}"#), "id"),
        (format!(r#"{{"id":"w","elements":[{text}]}}"#), "title"),
        (r#"{"id":"w","title":"T"}"#.to_owned(), "elements"),
        (with(r#""source":{}"#), "source.type"),
        (with(r#""source":{"type":"https"}"#), "source.url"),
        (with(r#""source":{"type":"countdown"}"#), "source.to"),
    ];
    for (text, path) in cases {
        assert_eq!(problem(&text), (path.to_owned(), Reason::Missing), "{text}");
    }
}

#[test]
fn what_an_element_must_have_is_reported_when_it_is_not_there() {
    let cases = [
        ("{}", "elements[0].type"),
        (r#"{"type":"text"}"#, "elements[0].text"),
        (r#"{"type":"stat"}"#, "elements[0].value"),
        (r#"{"type":"progress"}"#, "elements[0].value"),
        (r#"{"type":"ring"}"#, "elements[0].value"),
        (r#"{"type":"list"}"#, "elements[0].items"),
        (r#"{"type":"chart"}"#, "elements[0].values"),
        (r#"{"type":"button","action":"a"}"#, "elements[0].label"),
        (r#"{"type":"row"}"#, "elements[0].items"),
        (
            r#"{"type":"list","items":[{}]}"#,
            "elements[0].items[0].label",
        ),
    ];
    for (element, path) in cases {
        assert_eq!(
            problem(&bare(element)),
            (path.to_owned(), Reason::Missing),
            "{element}"
        );
    }
}

#[test]
fn an_unknown_field_is_refused_with_its_path() {
    let cases = [
        (with(r#""colour":"red""#), "colour"),
        (with(r#""Title":"x""#), "Title"),
        (with(r#""script":"alert(1)""#), "script"),
        (
            with(r#""source":{"type":"system","url":"https://example.com/"}"#),
            "source.url",
        ),
        (
            with(r#""source":{"type":"https","url":"https://example.com/","headers":{}}"#),
            "source.headers",
        ),
        (
            with(r#""source":{"type":"https","url":"https://example.com/","method":"POST"}"#),
            "source.method",
        ),
        (with(r#""title":{"nl":"a","en":"b","fr":"c"}"#), "title.fr"),
        (
            element(r#"{"type":"text","text":"x","color":"red"}"#),
            "elements[0].color",
        ),
        (
            element(r#"{"type":"text","text":"x","onclick":"x()"}"#),
            "elements[0].onclick",
        ),
        (
            element(r#"{"type":"stat","value":"1","max":3}"#),
            "elements[0].max",
        ),
        (
            element(r#"{"type":"button","label":"x","action":"a","command":"calc.exe"}"#),
            "elements[0].command",
        ),
        (
            element(r#"{"type":"list","items":[{"label":"x","href":"https://example.com/"}]}"#),
            "elements[0].items[0].href",
        ),
        (
            element(r#"{"type":"row","items":[{"type":"text","text":"x","extra":1}]}"#),
            "elements[0].items[0].extra",
        ),
        (
            element(r#"{"type":"row","items":[{"type":"text","text":"x"}],"gap":4}"#),
            "elements[0].gap",
        ),
    ];
    for (text, path) in cases {
        assert_eq!(problem(&text), (path.to_owned(), Reason::Unknown), "{text}");
    }
}

#[test]
fn a_text_per_language_comes_out_in_the_users_language() {
    let text = with(r#""title":{"nl":"Weer","en":"Weather"}"#);
    let title = |lang| {
        widget_text(&text, lang)
            .unwrap()
            .title
            .render(None, lang)
            .text
    };
    assert_eq!(title(Lang::Nl), "Weer");
    assert_eq!(title(Lang::En), "Weather");
    for lang in Lang::ALL {
        assert_eq!(fields::language_index(lang), usize::from(lang == Lang::En));
    }
}

#[test]
fn a_text_per_language_needs_every_language_and_each_is_checked() {
    for title in [r#"{"nl":"Weer"}"#, r#"{"en":"Weather"}"#, "{}"] {
        assert_eq!(
            problem(&with(&format!(r#""title":{title}"#))),
            ("title".to_owned(), Reason::Languages),
            "{title}"
        );
    }
    // The language that is not shown is checked as strictly as the other.
    for lang in Lang::ALL {
        let text = with(r#""title":{"nl":"goed","en":"{{broken"}"#);
        let problem = widget_text(&text, lang).unwrap_err();
        assert_eq!(problem.reason, Reason::Template(TemplateError::Unclosed));
        let text = with(r#""title":{"nl":"","en":"fine"}"#);
        assert_eq!(widget_text(&text, lang).unwrap_err().reason, Reason::Empty);
    }
}

#[test]
fn the_format_has_a_version() {
    assert!(read(&with(r#""version":1"#)).is_ok());
    assert!(read(&with(r#""version":1.0"#)).is_ok());
    assert_eq!(
        problem(&with(r#""version":2"#)),
        ("version".to_owned(), Reason::Newer)
    );
    assert_eq!(problem(&with(r#""version":99999"#)).1, Reason::Newer);
    assert_eq!(problem(&with(r#""version":0"#)).1, Reason::Range(1.0, 1.0));
    assert!(matches!(
        problem(&with(r#""version":-1"#)).1,
        Reason::Range(..)
    ));
}
