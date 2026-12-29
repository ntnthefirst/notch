//! Input the parser must refuse, and what it says about it.

use super::*;

/// The kind, line and column of the error for `text`.
fn error(text: &str) -> (ErrorKind, usize, usize) {
    match parse(text) {
        Ok(value) => panic!("{text:?} should not parse, but gave {value:?}"),
        Err(error) => (error.kind, error.line, error.column),
    }
}

fn kind(text: &str) -> ErrorKind {
    error(text).0
}

#[test]
fn other_whitespace_is_not_whitespace() {
    // A no-break space and a form feed are not JSON whitespace.
    assert_eq!(kind("\u{a0}1"), ErrorKind::Expected("a value"));
    assert_eq!(
        kind("1\u{c}"),
        ErrorKind::Expected("the end of the document")
    );
}

#[test]
fn a_byte_order_mark_in_front_is_skipped() {
    assert_eq!(parse("\u{feff}{}"), Ok(Value::Object(Object::new())));
    assert_eq!(
        parse_bytes(b"\xEF\xBB\xBF[1]").map(|v| v.as_array().map(<[Value]>::len)),
        Ok(Some(1))
    );
    // Only one, and only in front.
    assert_eq!(kind("\u{feff}\u{feff}{}"), ErrorKind::Expected("a value"));
    assert_eq!(error("\u{feff}x"), (ErrorKind::Expected("a value"), 1, 1));
}

#[test]
fn half_a_surrogate_pair_is_rejected() {
    assert_eq!(kind(r#""\ud834""#), ErrorKind::LoneSurrogate);
    assert_eq!(kind(r#""\ud834 \udd1e""#), ErrorKind::LoneSurrogate);
    assert_eq!(kind(r#""\udd1e""#), ErrorKind::LoneSurrogate);
    assert_eq!(kind(r#""\ud834\u0041""#), ErrorKind::LoneSurrogate);
    assert_eq!(kind(r#""\ud834\ud834""#), ErrorKind::LoneSurrogate);
}

#[test]
fn broken_escapes_are_rejected() {
    assert_eq!(kind(r#""\x41""#), ErrorKind::BadEscape);
    assert_eq!(kind(r#""\'""#), ErrorKind::BadEscape);
    assert_eq!(kind(r#""\u12g4""#), ErrorKind::BadEscape);
    assert_eq!(kind(r#""\u+123""#), ErrorKind::BadEscape);
    assert_eq!(kind(r#""\u12"#), ErrorKind::UnexpectedEnd);
    assert_eq!(kind("\"\\"), ErrorKind::UnexpectedEnd);
}

#[test]
fn raw_control_characters_in_a_string_are_rejected() {
    assert_eq!(kind("\"line\nbreak\""), ErrorKind::ControlCharacter);
    assert_eq!(kind("\"tab\there\""), ErrorKind::ControlCharacter);
    assert_eq!(kind("\"nul\0\""), ErrorKind::ControlCharacter);
    // DEL is allowed by the grammar.
    assert_eq!(parse("\"\u{7f}\""), Ok(Value::from("\u{7f}")));
}

#[test]
fn numbers_outside_the_grammar_are_rejected() {
    for text in [
        "01", "-01", "1.", "1.e3", "-", "-x", "1e", "1e+", "1E-", "00", "-.5",
    ] {
        assert_eq!(kind(text), ErrorKind::BadNumber, "{text}");
    }
    for text in [
        ".5",
        "+1",
        "NaN",
        "Infinity",
        "-Infinity",
        "0x10",
        "1_000",
        "1,5",
    ] {
        assert!(parse(text).is_err(), "{text}");
    }
}

#[test]
fn trailing_commas_are_rejected() {
    assert_eq!(error("[1, 2,]"), (ErrorKind::TrailingComma, 1, 6));
    assert_eq!(error("{\"a\": 1,\n}"), (ErrorKind::TrailingComma, 1, 8));
    assert_eq!(kind("[,]"), ErrorKind::Expected("a value"));
    assert_eq!(kind("[1,,2]"), ErrorKind::Expected("a value"));
    assert_eq!(kind("{,}"), ErrorKind::Expected("a key in double quotes"));
}

#[test]
fn comments_are_rejected() {
    assert_eq!(error("// note\n{}"), (ErrorKind::Comment, 1, 1));
    assert_eq!(error("{} // note"), (ErrorKind::Comment, 1, 4));
    assert_eq!(kind("[1, /* two */ 2]"), ErrorKind::Comment);
    assert_eq!(kind("{ /* key */ \"a\": 1 }"), ErrorKind::Comment);
    assert_eq!(kind("{\"a\": 1 /* next */, \"b\": 2}"), ErrorKind::Comment);
    assert_eq!(kind("# note\n1"), ErrorKind::Expected("a value"));
}

#[test]
fn duplicate_keys_are_rejected_where_the_repeat_stands() {
    assert_eq!(
        error("{\"a\": 1,\n \"b\": 2,\n \"a\": 3}"),
        (ErrorKind::DuplicateKey("a".to_owned()), 3, 2)
    );
    // The first repeat in the document is the one that is named.
    assert_eq!(
        kind(r#"{"z": 1, "a": 2, "z": 3, "a": 4}"#),
        ErrorKind::DuplicateKey("z".to_owned())
    );
    // An escaped spelling of the same key is the same key.
    assert_eq!(
        kind(r#"{"a": 1, "\u0061": 2}"#),
        ErrorKind::DuplicateKey("a".to_owned())
    );
    assert_eq!(
        kind(r#"{"": 1, "": 2}"#),
        ErrorKind::DuplicateKey(String::new())
    );
}

#[test]
fn very_many_keys_are_checked_quickly() {
    let members: Vec<String> = (0..20_000).map(|n| format!("\"key{n}\": {n}")).collect();
    let text = format!("{{{}}}", members.join(","));
    let value = parse(&text).unwrap();
    assert_eq!(value.as_object().map(Object::len), Some(20_000));

    let repeated = format!("{{{},\"key7\": 0}}", members.join(","));
    assert_eq!(kind(&repeated), ErrorKind::DuplicateKey("key7".to_owned()));
}

#[test]
fn malformed_structure_is_rejected() {
    assert_eq!(kind(""), ErrorKind::UnexpectedEnd);
    assert_eq!(kind("   "), ErrorKind::UnexpectedEnd);
    assert_eq!(kind("[1, 2"), ErrorKind::UnexpectedEnd);
    assert_eq!(kind("{\"a\": "), ErrorKind::UnexpectedEnd);
    assert_eq!(kind("\"open"), ErrorKind::UnexpectedEnd);
    assert_eq!(kind("[1 2]"), ErrorKind::Expected("',' or ']'"));
    assert_eq!(
        kind("{\"a\": 1 \"b\": 2}"),
        ErrorKind::Expected("',' or '}'")
    );
    assert_eq!(kind("{\"a\" 1}"), ErrorKind::Expected("':'"));
    assert_eq!(
        kind("{a: 1}"),
        ErrorKind::Expected("a key in double quotes")
    );
    assert_eq!(
        kind("{'a': 1}"),
        ErrorKind::Expected("a key in double quotes")
    );
    assert_eq!(
        kind("{1: 2}"),
        ErrorKind::Expected("a key in double quotes")
    );
    assert_eq!(kind("'text'"), ErrorKind::Expected("a value"));
    assert_eq!(kind("[1]]"), ErrorKind::Expected("the end of the document"));
    assert_eq!(
        kind("{} {}"),
        ErrorKind::Expected("the end of the document")
    );
    assert_eq!(kind("nul"), ErrorKind::Expected("a value"));
    assert_eq!(kind("True"), ErrorKind::Expected("a value"));
    assert_eq!(
        kind("truefalse"),
        ErrorKind::Expected("the end of the document")
    );
}

#[test]
fn errors_carry_line_and_column() {
    assert_eq!(
        error("{\n  \"a\": 1,\n  \"b\": oops\n}"),
        (ErrorKind::Expected("a value"), 3, 8)
    );
    assert_eq!(
        error("[1,\r\n 2,\r\n x]"),
        (ErrorKind::Expected("a value"), 3, 2)
    );
    // A column counts characters, so text beyond ASCII does not shift it.
    assert_eq!(
        error("[\"\u{e9}\u{4e2d}\u{1d11e}\", x]"),
        (ErrorKind::Expected("a value"), 1, 9)
    );
    assert_eq!(error("\"\\q\""), (ErrorKind::BadEscape, 1, 2));
    assert_eq!(error("[1, 05]"), (ErrorKind::BadNumber, 1, 5));
}

#[test]
fn an_error_reads_as_a_sentence() {
    let message = parse("{\n \"a\": 1,\n}").map_err(|error| error.to_string());
    assert_eq!(
        message,
        Err("line 2, column 8: a comma must be followed by another item".to_owned())
    );
    let message = parse(r#"{"a": 1, "a": 2}"#).map_err(|error| error.to_string());
    assert_eq!(
        message,
        Err("line 1, column 10: the key \"a\" appears twice".to_owned())
    );
}

#[test]
fn nesting_past_the_limit_is_rejected() {
    let depth = MAX_DEPTH + 1;
    let deep = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    assert_eq!(error(&deep), (ErrorKind::TooDeep, 1, depth));
    // Far past the limit must fail the same way, not exhaust the stack.
    assert_eq!(kind(&"[".repeat(200_000)), ErrorKind::TooDeep);
    assert_eq!(kind(&"{\"a\":".repeat(200_000)), ErrorKind::TooDeep);
}

#[test]
fn the_depth_limit_can_be_lowered_but_not_raised() {
    let shallow = Limits {
        max_depth: 2,
        ..Limits::default()
    };
    assert!(parse_with("[[1]]", shallow).is_ok());
    assert_eq!(
        parse_with("[[[1]]]", shallow).map_err(|e| e.kind),
        Err(ErrorKind::TooDeep)
    );
    assert_eq!(
        parse_with("{\"a\": [{}]}", shallow).map_err(|e| e.kind),
        Err(ErrorKind::TooDeep)
    );

    let scalars_only = Limits {
        max_depth: 0,
        ..Limits::default()
    };
    assert!(parse_with("1", scalars_only).is_ok());
    assert_eq!(
        parse_with("[]", scalars_only).map_err(|e| e.kind),
        Err(ErrorKind::TooDeep)
    );

    let greedy = Limits {
        max_depth: usize::MAX,
        ..Limits::default()
    };
    let deep = "[".repeat(MAX_DEPTH + 1);
    assert_eq!(
        parse_with(&deep, greedy).map_err(|e| e.kind),
        Err(ErrorKind::TooDeep)
    );
}

#[test]
fn input_past_the_size_limit_is_rejected_unread() {
    let small = Limits {
        max_bytes: 8,
        ..Limits::default()
    };
    assert!(parse_with("[1,2,3]", small).is_ok());
    assert!(parse_with("[1,2,34]", small).is_ok());
    let error = parse_with("[1,2,345]", small).unwrap_err();
    assert_eq!(
        (error.kind, error.line, error.column),
        (ErrorKind::TooLarge, 1, 1)
    );

    let large = vec![b' '; MAX_BYTES + 1];
    assert_eq!(
        parse_bytes(&large).map_err(|e| e.kind),
        Err(ErrorKind::TooLarge)
    );
}

#[test]
fn bytes_that_are_not_utf8_are_rejected_where_they_break() {
    let error = parse_bytes(b"[\"ok\",\n \"\xff\"]").unwrap_err();
    assert_eq!(
        (error.kind, error.line, error.column),
        (ErrorKind::NotUtf8, 2, 3)
    );
    // UTF-16, as some Windows tools write it.
    assert!(parse_bytes(b"\xff\xfe{\0}\0").is_err());
}
