//! Countdowns, ticks and buttons.

use super::source_tests::sourced;
use super::testing::{element, problem, read, with};
use super::*;
use crate::theme::widgets as theme;
use crate::widgets::model::{ButtonAction, Element};
use crate::widgets::template::TemplateError;

#[test]
fn a_countdown_needs_real_dates_in_order() {
    let countdown = |fields: &str| sourced(&format!(r#"{{"type":"countdown",{fields}}}"#), "");
    assert!(read(&countdown(r#""to":"2027-01-01T09:30""#)).is_ok());
    assert!(
        read(&with(
            r#""params":{"date":"2027-06-01"},"source":{"type":"countdown","to":"{{param.date}}"}"#
        ))
        .is_ok()
    );
    for to in ["tomorrow", "2027-02-30", "01/01/2027", "2027-01-01T25:00"] {
        assert_eq!(
            problem(&countdown(&format!(r#""to":"{to}""#))),
            ("source.to".to_owned(), Reason::BadDate),
            "{to}"
        );
    }
    assert_eq!(
        problem(&countdown(r#""to":20270101"#)),
        ("source.to".to_owned(), Reason::NeedsText)
    );
    assert_eq!(
        problem(&countdown(r#""to":"{{days}}""#)),
        (
            "source.to".to_owned(),
            Reason::Template(TemplateError::DataHere)
        )
    );
    for from in ["2027-01-01", "2027-01-02", "2099-01-01"] {
        assert_eq!(
            problem(&countdown(&format!(r#""to":"2027-01-01","from":"{from}""#))),
            ("source.from".to_owned(), Reason::DateOrder),
            "{from}"
        );
    }
    assert_eq!(
        problem(&countdown(r#""to":"2027-01-01","from":"never""#)),
        ("source.from".to_owned(), Reason::BadDate)
    );
}

fn checklist(items: &str) -> String {
    format!(
        r#"{{"id":"w","title":"T","source":{{"type":"checklist"}},
            "elements":[{{"type":"list","items":[{items}]}}]}}"#
    )
}

#[test]
fn ticks_belong_to_a_checklist() {
    let widget = read(&checklist(
        r#"{"label":"Melk","check":"milk"},{"label":"Brood","check":"bread"},{"label":"Los"}"#,
    ))
    .unwrap();
    assert_eq!(widget.source, Some(Source::Checklist));
    assert_eq!(widget.refresh_ms, None);
    let [Element::List(list)] = widget.elements.as_slice() else {
        panic!("a list expected");
    };
    let checks: Vec<_> = list
        .items
        .iter()
        .map(|item| item.check.as_deref())
        .collect();
    assert_eq!(checks, [Some("milk"), Some("bread"), None]);

    assert_eq!(
        problem(&element(
            r#"{"type":"list","items":[{"label":"x","check":"a"}]}"#
        )),
        (
            "elements[0].items[0].check".to_owned(),
            Reason::NeedsChecklist
        )
    );
    assert_eq!(
        problem(&checklist(r#"{"label":"x"}"#)),
        ("source".to_owned(), Reason::NoChecks)
    );
}

#[test]
fn a_tick_has_a_name_that_is_used_once() {
    assert_eq!(
        problem(&checklist(
            r#"{"label":"x","check":"a"},{"label":"y","check":"a"}"#
        )),
        ("elements[0].items[1].check".to_owned(), Reason::Duplicate)
    );
    let across_lists = r#"{"id":"w","title":"T","source":{"type":"checklist"},"elements":[
        {"type":"list","items":[{"label":"x","check":"a"}]},
        {"type":"row","items":[{"type":"list","items":[{"label":"y","check":"a"}]}]}]}"#;
    assert_eq!(
        problem(across_lists),
        (
            "elements[1].items[0].items[0].check".to_owned(),
            Reason::Duplicate
        )
    );
    for name in ["A", "1a", "a-b", "a b", "../state", "a/b", "con.json"] {
        let (path, reason) = problem(&checklist(&format!(r#"{{"label":"x","check":"{name}"}}"#)));
        assert_eq!(path, "elements[0].items[0].check", "{name}");
        assert_eq!(reason, Reason::BadName, "{name}");
    }
    assert_eq!(
        problem(&checklist(r#"{"label":"x","check":true}"#)).1,
        Reason::NeedsText
    );
}

fn button(fields: &str) -> String {
    element(&format!(r#"{{"type":"button","label":"Go",{fields}}}"#))
}

#[test]
fn a_button_opens_a_link_or_reports_an_action_and_nothing_else() {
    let action = |text: &str| match &read(text).unwrap().elements[0] {
        Element::Button(button) => button.action.clone(),
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(
        action(&button(r#""action":"refresh_now""#)),
        ButtonAction::Report("refresh_now".to_owned())
    );
    let ButtonAction::Open(link) = action(&button(r#""open":"https://example.com/a?b=c#d""#))
    else {
        panic!("a link expected");
    };
    assert_eq!(link.as_str(), "https://example.com/a?b=c#d");

    for fields in [
        r#""open":"https://example.com/","action":"go""#,
        r#""style":"primary""#,
    ] {
        let (path, reason) = problem(&button(fields));
        assert_eq!(path, "elements[0]", "{fields}");
        assert_eq!(reason, Reason::OpenOrAction, "{fields}");
    }
    assert_eq!(
        problem(&element(r#"{"type":"button","label":"Go"}"#)),
        ("elements[0]".to_owned(), Reason::OpenOrAction)
    );
}

#[test]
fn an_action_is_only_a_name() {
    for name in [
        "Go",
        "1go",
        "go-now",
        "go now",
        "calc.exe",
        "cmd /c calc",
        "powershell -enc AAAA",
        "../run",
        "run()",
        "a;b",
        "",
    ] {
        let text = button(&format!(r#""action":"{name}""#));
        let (path, reason) = problem(&text);
        assert_eq!(path, "elements[0].action", "{name}");
        assert!(
            matches!(reason, Reason::BadName | Reason::Empty),
            "{name}: {reason:?}"
        );
    }
    let long = "a".repeat(theme::NAME_MAX_CHARS + 1);
    assert_eq!(
        problem(&button(&format!(r#""action":"{long}""#))).1,
        Reason::TooLong(theme::NAME_MAX_CHARS)
    );
}
