//! Sources, refresh, parameters, ticks and buttons.

use super::testing::{element, problem, read, with};
use super::*;
use crate::net::UrlError;
use crate::theme::clock::SECOND_MS;
use crate::theme::widgets as theme;
use crate::widgets::local::countdown::Moment;
use crate::widgets::model::{ButtonAction, Element};
use crate::widgets::template::TemplateError;

fn sourced(source: &str, more: &str) -> String {
    with(&format!(r#""source":{source}{more}"#))
}

const HTTPS: &str = r#"{"type":"https","url":"https://api.example.com/data"}"#;

#[test]
fn every_kind_of_source_is_read() {
    let https = read(&sourced(HTTPS, "")).unwrap();
    assert!(https.source.as_ref().is_some_and(Source::is_network));

    let system = read(&sourced(r#"{"type":"system"}"#, "")).unwrap();
    assert_eq!(system.source, Some(Source::System));

    let countdown = read(&sourced(
        r#"{"type":"countdown","to":"2027-01-01","from":"2026-01-01T12:00"}"#,
        "",
    ))
    .unwrap();
    let Some(Source::Countdown(countdown)) = countdown.source else {
        panic!("a countdown expected");
    };
    assert_eq!(countdown.to, Moment::parse("2027-01-01").unwrap());
    assert_eq!(countdown.from, Moment::parse("2026-01-01T12:00"));

    let unknown = problem(&sourced(r#"{"type":"file"}"#, ""));
    assert_eq!(unknown.0, "source.type");
    assert_eq!(
        unknown.1,
        Reason::OneOf(vec!["https", "system", "countdown", "checklist"])
    );
}

#[test]
fn a_source_on_the_network_refreshes_no_faster_than_the_minimum() {
    let refresh = |more: &str| read(&sourced(HTTPS, more)).map(|widget| widget.refresh_ms);
    let min = theme::REFRESH_MIN_MS / SECOND_MS;
    let max = theme::REFRESH_MAX_MS / SECOND_MS;
    assert_eq!(refresh(""), Ok(Some(theme::REFRESH_DEFAULT_MS)));
    assert_eq!(
        refresh(&format!(r#","refresh":{min}"#)),
        Ok(Some(theme::REFRESH_MIN_MS))
    );
    assert_eq!(
        refresh(&format!(r#","refresh":{max}"#)),
        Ok(Some(theme::REFRESH_MAX_MS))
    );
    for seconds in [0, 1, 59, min - 1, max + 1, u64::MAX] {
        let problem = refresh(&format!(r#","refresh":{seconds}"#)).unwrap_err();
        assert_eq!(problem.path, "refresh");
        assert_eq!(problem.reason, Reason::Range(min as f64, max as f64));
    }
    const { assert!(theme::REFRESH_DEFAULT_MS >= theme::REFRESH_MIN_MS) };
}

#[test]
fn a_source_on_this_computer_may_refresh_every_second() {
    for source in [
        r#"{"type":"system"}"#,
        r#"{"type":"countdown","to":"2027-01-01"}"#,
    ] {
        let refresh = |more: &str| read(&sourced(source, more)).map(|widget| widget.refresh_ms);
        assert_eq!(refresh(""), Ok(Some(theme::LOCAL_REFRESH_DEFAULT_MS)));
        assert_eq!(refresh(r#","refresh":1"#), Ok(Some(SECOND_MS)));
        assert!(matches!(
            refresh(r#","refresh":0"#).unwrap_err().reason,
            Reason::Range(..)
        ));
    }
}

#[test]
fn refresh_needs_a_source_that_refreshes() {
    assert_eq!(
        problem(&with(r#""refresh":60"#)),
        ("refresh".to_owned(), Reason::NoRefresh)
    );
    let checklist = r#"{"id":"w","title":"T","source":{"type":"checklist"},"refresh":60,
        "elements":[{"type":"list","items":[{"label":"x","check":"a"}]}]}"#;
    assert_eq!(
        problem(checklist),
        ("refresh".to_owned(), Reason::NoRefresh)
    );
}

#[test]
fn a_source_address_is_held_to_the_address_rules() {
    let cases = [
        ("http://api.example.com/", UrlError::NotHttps),
        ("file:///C:/Users/me/secret.json", UrlError::NotHttps),
        ("\\\\\\\\server\\\\share\\\\x.json", UrlError::NotHttps),
        ("api.example.com/data", UrlError::NotHttps),
        ("https://localhost:8080/", UrlError::Local),
        ("https://127.0.0.1/", UrlError::Local),
        ("https://192.168.1.1/status", UrlError::Local),
        ("https://[::1]/", UrlError::Local),
        ("https://router/", UrlError::Local),
        ("https://nas.local/", UrlError::Local),
        ("https://2130706433/", UrlError::BadHost),
        ("https://user:pw@api.example.com/", UrlError::Credentials),
        ("https://api.example.com/#x", UrlError::Fragment),
        ("https://api.example.com/a b", UrlError::BadCharacter),
    ];
    for (url, error) in cases {
        let text = sourced(&format!(r#"{{"type":"https","url":"{url}"}}"#), "");
        assert_eq!(
            problem(&text),
            ("source.url".to_owned(), Reason::Url(error)),
            "{url}"
        );
    }
}

#[test]
fn a_source_address_takes_parameters_but_no_data() {
    let text = with(
        r#""params":{"owner":"rust-lang","repo":"rust"},
           "source":{"type":"https","url":"https://api.example.com/repos/{{param.owner}}/{{param.repo}}"}"#,
    );
    let Some(Source::Https(url)) = read(&text).unwrap().source else {
        panic!("an https source expected");
    };
    assert_eq!(url.as_str(), "https://api.example.com/repos/rust-lang/rust");

    let data = sourced(
        r#"{"type":"https","url":"https://api.example.com/{{next_page}}"}"#,
        "",
    );
    assert_eq!(
        problem(&data),
        (
            "source.url".to_owned(),
            Reason::Template(TemplateError::DataHere)
        )
    );
}

#[test]
fn an_address_keeps_its_longest_length_with_the_parameters_filled_in() {
    // The value is longer than the `{{param.q}}` it takes the place of, so
    // the text in the file fits where the address it becomes does not.
    const VALUE: &str = "0123456789012345678901234567890123456789";
    let sourced_with = |path: &str| {
        with(&format!(
            r#""params":{{"q":"{VALUE}"}},
               "source":{{"type":"https","url":"https://api.example.com/{path}{{{{param.q}}}}"}}"#
        ))
    };
    let room = theme::URL_MAX_CHARS - "https://api.example.com/".len() - VALUE.len();
    let Some(Source::Https(url)) = read(&sourced_with(&"a".repeat(room))).unwrap().source else {
        panic!("an https source expected");
    };
    assert_eq!(url.as_str().len(), theme::URL_MAX_CHARS);
    assert_eq!(
        problem(&sourced_with(&"a".repeat(room + 1))),
        ("source.url".to_owned(), Reason::Url(UrlError::TooLong))
    );
    const { assert!(theme::URL_MAX_CHARS <= crate::theme::net::URL_MAX_CHARS) };
}

#[test]
fn a_parameter_cannot_change_where_a_source_points() {
    // The value is percent-encoded, so it stays one part of a path. In the
    // place of the server name it makes no valid name at all.
    let in_path = with(
        r#""params":{"repo":"../../admin?x=1#y"},
           "source":{"type":"https","url":"https://api.example.com/repos/{{param.repo}}"}"#,
    );
    let Some(Source::Https(url)) = read(&in_path).unwrap().source else {
        panic!("an https source expected");
    };
    assert_eq!(url.host(), "api.example.com");
    assert_eq!(url.target(), "/repos/..%2F..%2Fadmin%3Fx%3D1%23y");

    for value in ["localhost", "127.0.0.1", "evil.example/", "a@b", "x:8080"] {
        let as_host = with(&format!(
            r#""params":{{"host":"{value}"}},
               "source":{{"type":"https","url":"https://{{{{param.host}}}}/data"}}"#
        ));
        let (path, reason) = problem(&as_host);
        assert_eq!(path, "source.url", "{value}");
        assert!(
            matches!(
                reason,
                Reason::Url(UrlError::Local | UrlError::BadHost | UrlError::BadPort)
            ),
            "{value}: {reason:?}"
        );
    }
}

#[test]
fn parameters_are_named_values() {
    let widget = read(&with(
        r#""params":{"place":"Gent","lat":"51.05"},"title":"{{param.place}} {{param.lat}}""#,
    ))
    .unwrap();
    assert_eq!(widget.params.get("place"), Some("Gent"));
    assert_eq!(widget.title.render(None, Lang::Nl).text, "Gent 51.05");

    let many: Vec<String> = (0..=theme::PARAMS_MAX)
        .map(|n| format!(r#""p{n}":"x""#))
        .collect();
    assert!(read(&with(&format!(r#""params":{{{}}}"#, many[1..].join(",")))).is_ok());
    assert_eq!(
        problem(&with(&format!(r#""params":{{{}}}"#, many.join(",")))),
        ("params".to_owned(), Reason::TooMany(theme::PARAMS_MAX))
    );

    for name in ["Place", "2nd", "a-b", "a b", "", "__proto__", "a.b"] {
        let (path, reason) = problem(&with(&format!(r#""params":{{"{name}":"x"}}"#)));
        assert!(path.starts_with("params."), "{name}: {path}");
        assert_eq!(reason, Reason::BadName, "{name}");
    }
    let long = "x".repeat(theme::PARAM_VALUE_MAX_CHARS + 1);
    assert_eq!(
        problem(&with(&format!(r#""params":{{"a":"{long}"}}"#))),
        (
            "params.a".to_owned(),
            Reason::TooLong(theme::PARAM_VALUE_MAX_CHARS)
        )
    );
    assert_eq!(
        problem(&with(r#""params":{"a":""}"#)),
        ("params.a".to_owned(), Reason::Empty)
    );
    assert_eq!(
        problem(&with(r#""params":{"a":"x\u0000y"}"#)),
        ("params.a".to_owned(), Reason::Characters)
    );
}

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
