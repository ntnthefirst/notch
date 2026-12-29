//! Types, templates and the numbers of bars, rings and charts.

use super::testing::{element, problem, read, with};
use super::*;
use crate::theme::widgets as theme;
use crate::widgets::model::{Amount, Element};
use crate::widgets::template::TemplateError;

/// Checks that each text, wrapped into a widget, is refused at its path
/// for its reason.
fn refused(cases: &[(&str, &str, Reason)], wrap: fn(&str) -> String, prefix: &str) {
    for (text, path, reason) in cases {
        let expected = (format!("{prefix}{path}"), reason.clone());
        assert_eq!(problem(&wrap(text)), expected, "{text}");
    }
}

#[test]
fn every_field_of_a_widget_has_a_type() {
    let system = r#""source":{"type":"system"}"#;
    let cases = [
        (r#""title":5"#, "title", Reason::NeedsText),
        (r#""title":["a"]"#, "title", Reason::NeedsText),
        (
            r#""title":{"nl":1,"en":"b"}"#,
            "title.nl",
            Reason::NeedsText,
        ),
        (r#""$schema":true"#, "$schema", Reason::NeedsText),
        (r#""version":"1""#, "version", Reason::NeedsWhole),
        (r#""params":"x""#, "params", Reason::NeedsObject),
        (r#""params":{"a":1}"#, "params.a", Reason::NeedsText),
        (
            r#""source":"https://x.example/""#,
            "source",
            Reason::NeedsObject,
        ),
        (
            r#""source":{"type":"https","url":7}"#,
            "source.url",
            Reason::NeedsText,
        ),
    ];
    refused(&cases, with, "");
    for refresh in [r#""60""#, "2.5", "true", "[60]"] {
        assert_eq!(
            problem(&with(&format!("{system},\"refresh\":{refresh}"))),
            ("refresh".to_owned(), Reason::NeedsWhole),
            "{refresh}"
        );
    }
    assert_eq!(
        problem(r#"{"id":"w","title":"T","elements":{"type":"text"}}"#),
        ("elements".to_owned(), Reason::NeedsList)
    );
}

#[test]
fn every_field_of_a_text_a_stat_a_bar_and_a_ring_has_a_type() {
    let cases = [
        (r#""text""#, "", Reason::NeedsObject),
        (r#"[{"type":"text","text":"x"}]"#, "", Reason::NeedsObject),
        (r#"{"type":"text","text":7}"#, ".text", Reason::NeedsText),
        (
            r#"{"type":"text","text":"x","lines":"2"}"#,
            ".lines",
            Reason::NeedsWhole,
        ),
        (
            r#"{"type":"text","text":"x","lines":1.5}"#,
            ".lines",
            Reason::NeedsWhole,
        ),
        (r#"{"type":"stat","value":42}"#, ".value", Reason::NeedsText),
        (
            r#"{"type":"stat","value":"1","unit":1}"#,
            ".unit",
            Reason::NeedsText,
        ),
        (
            r#"{"type":"progress","value":1,"max":"10"}"#,
            ".max",
            Reason::NeedsNumber,
        ),
        (
            r#"{"type":"progress","value":true}"#,
            ".value",
            Reason::OnePlaceholder,
        ),
        (
            r#"{"type":"progress","value":[1]}"#,
            ".value",
            Reason::OnePlaceholder,
        ),
        (
            r#"{"type":"ring","value":null}"#,
            ".value",
            Reason::OnePlaceholder,
        ),
        (
            r#"{"type":"ring","value":1,"label":5}"#,
            ".label",
            Reason::NeedsText,
        ),
    ];
    refused(&cases, element, "elements[0]");
    for kind in ["7", r#""html""#, r#""script""#, r#""Text""#, "null"] {
        let (path, reason) = problem(&element(&format!(r#"{{"type":{kind}}}"#)));
        assert_eq!(path, "elements[0].type", "{kind}");
        assert!(matches!(reason, Reason::OneOf(_)), "{kind}");
    }
}

#[test]
fn every_field_of_a_list_a_chart_a_button_and_a_row_has_a_type() {
    let cases = [
        (
            r#"{"type":"list","items":{"label":"x"}}"#,
            ".items",
            Reason::NeedsList,
        ),
        (
            r#"{"type":"list","items":["x"]}"#,
            ".items[0]",
            Reason::NeedsObject,
        ),
        (
            r#"{"type":"list","items":[{"label":1}]}"#,
            ".items[0].label",
            Reason::NeedsText,
        ),
        (
            r#"{"type":"chart","values":7}"#,
            ".values",
            Reason::OnePlaceholder,
        ),
        (
            r#"{"type":"chart","values":[1,"2"]}"#,
            ".values[1]",
            Reason::NeedsNumber,
        ),
        (
            r#"{"type":"chart","values":[1],"min":"0"}"#,
            ".min",
            Reason::NeedsNumber,
        ),
        (
            r#"{"type":"button","label":"x","action":5}"#,
            ".action",
            Reason::NeedsText,
        ),
        (
            r#"{"type":"button","label":"x","open":["x"]}"#,
            ".open",
            Reason::NeedsText,
        ),
        (
            r#"{"type":"button","label":7,"action":"a"}"#,
            ".label",
            Reason::NeedsText,
        ),
        (r#"{"type":"row","items":"x"}"#, ".items", Reason::NeedsList),
        (
            r#"{"type":"row","items":["x"]}"#,
            ".items[0]",
            Reason::NeedsObject,
        ),
    ];
    refused(&cases, element, "elements[0]");
}

#[test]
fn templates_are_checked_where_they_stand() {
    let cases = [
        (
            element(r#"{"type":"text","text":"{{a"}"#),
            "elements[0].text",
            TemplateError::Unclosed,
        ),
        (
            element(r#"{"type":"stat","value":"{{a | shout}}"}"#),
            "elements[0].value",
            TemplateError::UnknownFilter,
        ),
        (
            element(r#"{"type":"stat","value":"1","label":"{{a b}}"}"#),
            "elements[0].label",
            TemplateError::BadPath,
        ),
        (
            element(r#"{"type":"list","items":[{"label":"{{param.x}}"}]}"#),
            "elements[0].items[0].label",
            TemplateError::UnknownParam,
        ),
        (
            element(r#"{"type":"progress","value":"{{a"}"#),
            "elements[0].value",
            TemplateError::Unclosed,
        ),
        (
            with(r#""source":{"type":"system"},"title":"{{a | fixed:9}}""#),
            "title",
            TemplateError::BadArgument,
        ),
    ];
    for (text, path, error) in cases {
        assert_eq!(
            problem(&text),
            (path.to_owned(), Reason::Template(error)),
            "{text}"
        );
    }
}

#[test]
fn data_needs_a_source() {
    let without = |element: &str| format!(r#"{{"id":"w","title":"T","elements":[{element}]}}"#);
    let cases = [
        (r#"{"type":"text","text":"{{a}}"}"#, "elements[0].text"),
        (r#"{"type":"stat","value":"{{a}}"}"#, "elements[0].value"),
        (
            r#"{"type":"progress","value":"{{a}}"}"#,
            "elements[0].value",
        ),
        (r#"{"type":"ring","value":"{{a}}"}"#, "elements[0].value"),
        (r#"{"type":"chart","values":"{{a}}"}"#, "elements[0].values"),
        (
            r#"{"type":"button","label":"{{a}}","action":"x"}"#,
            "elements[0].label",
        ),
        (
            r#"{"type":"list","items":[{"label":"x","value":"{{a}}"}]}"#,
            "elements[0].items[0].value",
        ),
    ];
    for (element, path) in cases {
        assert_eq!(
            problem(&without(element)),
            (path.to_owned(), Reason::NeedsSource),
            "{element}"
        );
        assert!(read(&super::testing::element(element)).is_ok(), "{element}");
    }
    assert_eq!(
        problem(r#"{"id":"w","title":"{{a}}","elements":[{"type":"text","text":"x"}]}"#),
        ("title".to_owned(), Reason::NeedsSource)
    );
}

#[test]
fn a_bar_or_a_ring_takes_a_number_or_one_placeholder() {
    for kind in ["progress", "ring"] {
        let read_value = |value: &str| {
            let widget = read(&element(&format!(r#"{{"type":"{kind}","value":{value}}}"#)))?;
            Ok::<_, Problem>(match &widget.elements[0] {
                Element::Progress(progress) => (progress.value.clone(), progress.max),
                Element::Ring(ring) => (ring.value.clone(), ring.max),
                other => panic!("unexpected {other:?}"),
            })
        };
        assert_eq!(read_value("42").unwrap(), (Amount::Fixed(42.0), 100.0));
        assert_eq!(read_value("-3.5").unwrap().0, Amount::Fixed(-3.5));
        assert_eq!(
            read_value(r#""{{memory.percent}}""#).unwrap().0,
            Amount::Path("memory.percent".to_owned())
        );
        for value in [
            r#""50""#,
            r#""{{a}}%""#,
            r#""{{a | fixed}}""#,
            r#""{{a}} {{b}}""#,
            r#""""#,
        ] {
            assert_eq!(
                read_value(value).unwrap_err().reason,
                Reason::OnePlaceholder,
                "{value}"
            );
        }
        for value in ["1e13", "-1e13", "1e400"] {
            assert_eq!(
                read_value(value).unwrap_err().reason,
                Reason::Range(-theme::AMOUNT_MAX, theme::AMOUNT_MAX),
                "{value}"
            );
        }
        for max in ["0", "-1", "1e-9", "1e13"] {
            let text = element(&format!(r#"{{"type":"{kind}","value":1,"max":{max}}}"#));
            assert_eq!(
                problem(&text),
                (
                    "elements[0].max".to_owned(),
                    Reason::Range(theme::SCALE_MIN, theme::AMOUNT_MAX)
                ),
                "{max}"
            );
        }
    }
}

#[test]
fn a_chart_scale_runs_from_low_to_high() {
    assert!(
        read(&element(
            r#"{"type":"chart","values":[1,2],"min":-5,"max":5}"#
        ))
        .is_ok()
    );
    assert!(read(&element(r#"{"type":"chart","values":[1,2],"max":5}"#)).is_ok());
    for (min, max) in [("5", "5"), ("6", "5"), ("0", "-1")] {
        let text = element(&format!(
            r#"{{"type":"chart","values":[1,2],"min":{min},"max":{max}}}"#
        ));
        assert_eq!(
            problem(&text),
            ("elements[0].min".to_owned(), Reason::MinMax)
        );
    }
    assert_eq!(
        problem(&element(r#"{"type":"chart","values":[1,1e13]}"#)),
        (
            "elements[0].values[1]".to_owned(),
            Reason::Range(-theme::AMOUNT_MAX, theme::AMOUNT_MAX)
        )
    );
    assert!(matches!(
        problem(&element(r#"{"type":"chart","values":[1],"kind":"pie"}"#)),
        (path, Reason::OneOf(_)) if path == "elements[0].kind"
    ));
}
