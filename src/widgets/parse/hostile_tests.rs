//! Input that was written to break things: size, depth, shape and names.

use super::testing::{element, problem, read, with};
use super::*;
use crate::json::Object;
use crate::theme::widgets as theme;

#[test]
fn a_huge_file_is_refused_before_it_is_read() {
    let padding = " ".repeat(theme::FILE_MAX_BYTES);
    let valid = with(r#""size":"small""#);
    assert_eq!(
        read(&format!("{padding}{valid}")).unwrap_err(),
        Problem::whole(Reason::TooLarge)
    );
    let long = "x".repeat(theme::FILE_MAX_BYTES);
    assert_eq!(
        read(&with(&format!(r#""title":"{long}""#))).unwrap_err(),
        Problem::whole(Reason::TooLarge)
    );
    let megabytes = "[".repeat(8 * 1024 * 1024);
    assert_eq!(
        read(&megabytes).unwrap_err(),
        Problem::whole(Reason::TooLarge)
    );
}

#[test]
fn a_huge_value_in_memory_is_refused_as_well() {
    let mut object = Object::new();
    object.insert("id", Value::from("w"));
    object.insert("title", Value::from("x".repeat(theme::FILE_MAX_BYTES)));
    assert_eq!(
        widget(&Value::Object(object), Lang::Nl).unwrap_err(),
        Problem::whole(Reason::TooLarge)
    );

    let many = Value::Array(vec![Value::Null; theme::FILE_MAX_BYTES]);
    let mut object = Object::new();
    object.insert("elements", many);
    assert_eq!(
        widget(&Value::Object(object), Lang::Nl).unwrap_err(),
        Problem::whole(Reason::TooLarge)
    );
}

#[test]
fn deep_nesting_is_refused() {
    for depth in [FILE_MAX_DEPTH + 1, 100, 5000] {
        let deep = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let text = with(&format!(r#""params":{deep}"#));
        assert_eq!(
            read(&text).unwrap_err(),
            Problem::whole(Reason::TooDeep),
            "{depth}"
        );
        let objects = format!("{}1{}", r#"{"a":"#.repeat(depth), "}".repeat(depth));
        assert_eq!(
            read(&objects).unwrap_err(),
            Problem::whole(Reason::TooDeep),
            "{depth}"
        );
    }
    // Deep, but in a place the format does not know: refused for that.
    let shallow = format!("{}{}", "[".repeat(8), "]".repeat(8));
    assert_eq!(
        problem(&with(&format!(r#""extra":{shallow}"#))),
        ("extra".to_owned(), Reason::Unknown)
    );
}

#[test]
fn what_is_not_a_widget_is_refused_with_a_reason() {
    let cases = [
        ("", Reason::NotJson(1)),
        ("   ", Reason::NotJson(1)),
        ("{", Reason::NotJson(1)),
        ("{\n\"id\": \"w\",\n\"title\": }", Reason::NotJson(3)),
        ("<html><script>alert(1)</script></html>", Reason::NotJson(1)),
        ("MZ\u{90}\u{0}\u{3}", Reason::NotJson(1)),
        ("{'id':'w'}", Reason::NotJson(1)),
        (r#"{"id":"w",}"#, Reason::NotJson(1)),
        (r#"{"id":"w"} trailing"#, Reason::NotJson(1)),
    ];
    for (text, reason) in cases {
        assert_eq!(read(text).unwrap_err(), Problem::whole(reason), "{text:?}");
    }
    for text in ["null", "true", "42", r#""widget""#, "[]", r#"[{"id":"w"}]"#] {
        assert_eq!(
            read(text).unwrap_err(),
            Problem::whole(Reason::NeedsObject),
            "{text}"
        );
    }
}

#[test]
fn an_id_cannot_name_a_place_outside_the_folder() {
    let ids = [
        "../evil",
        "..\\\\evil",
        "..",
        ".",
        "a/b",
        "a\\\\b",
        "/etc/passwd",
        "C:\\\\Windows\\\\win.ini",
        "C:evil",
        "\\\\\\\\server\\\\share",
        "evil.json",
        "evil.exe",
        ".hidden",
        "a..b",
        "name:stream",
        "con",
        "nul",
        "com1",
        "lpt9",
        "aux",
        "prn",
        "%2e%2e%2fevil",
        "a b",
        " a",
        "a ",
        "A",
        "\u{e9}t\u{e9}",
        "a\\u0000b",
        "a\\nb",
        "*",
        "a?b",
        "<a>",
        "a|b",
        "\\\"a\\\"",
        "-a",
        "_a",
        "",
    ];
    for id in ids {
        let text =
            format!(r#"{{"id":"{id}","title":"T","elements":[{{"type":"text","text":"x"}}]}}"#);
        assert_eq!(problem(&text), ("id".to_owned(), Reason::BadId), "{id:?}");
    }
    let long = "a".repeat(theme::ID_MAX_CHARS + 1);
    let text =
        format!(r#"{{"id":"{long}","title":"T","elements":[{{"type":"text","text":"x"}}]}}"#);
    assert_eq!(problem(&text), ("id".to_owned(), Reason::BadId));
    for id in ["5", "null", "[\"a\"]", "{\"a\":1}", "true"] {
        let text =
            format!(r#"{{"id":{id},"title":"T","elements":[{{"type":"text","text":"x"}}]}}"#);
        assert_eq!(problem(&text), ("id".to_owned(), Reason::NeedsText), "{id}");
    }
}

#[test]
fn duplicate_fields_cannot_hide_a_value() {
    // The JSON reader keeps one value per name; whichever it keeps is
    // validated, so a bad one is never let through beside a good one.
    let text = with(r#""size":"small","size":"enormous""#);
    let outcome = read(&text);
    match outcome {
        Ok(widget) => assert_eq!(widget.size, Size::Small),
        Err(problem) => assert!(
            matches!(problem.reason, Reason::OneOf(_) | Reason::NotJson(_)),
            "{problem:?}"
        ),
    }
}

#[test]
fn numbers_at_the_edges_are_refused_not_wrapped() {
    for lines in ["4294967297", "18446744073709551617", "1e3", "-0.5"] {
        let text = element(&format!(r#"{{"type":"text","text":"x","lines":{lines}}}"#));
        let (path, reason) = problem(&text);
        assert_eq!(path, "elements[0].lines", "{lines}");
        assert!(
            matches!(reason, Reason::Range(..) | Reason::NeedsWhole),
            "{lines}: {reason:?}"
        );
    }
    for refresh in ["-300", "1e99", "18446744073709551616", "300.5"] {
        let text = with(&format!(
            r#""source":{{"type":"https","url":"https://example.com/"}},"refresh":{refresh}"#
        ));
        let (path, reason) = problem(&text);
        assert_eq!(path, "refresh", "{refresh}");
        assert!(
            matches!(reason, Reason::Range(..) | Reason::NeedsWhole),
            "{refresh}: {reason:?}"
        );
    }
}
