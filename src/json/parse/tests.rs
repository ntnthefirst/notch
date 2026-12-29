//! Input the parser must read.

use super::*;

fn string(text: &str) -> Option<String> {
    parse(text).ok()?.as_str().map(str::to_owned)
}

#[test]
fn reads_every_kind_of_value() {
    assert_eq!(parse("null"), Ok(Value::Null));
    assert_eq!(parse("true"), Ok(Value::Bool(true)));
    assert_eq!(parse("false"), Ok(Value::Bool(false)));
    assert_eq!(parse("\"text\""), Ok(Value::from("text")));
    assert_eq!(parse("42"), Ok(Value::from(42_i64)));
    assert_eq!(parse("[]"), Ok(Value::Array(Vec::new())));
    assert_eq!(parse("{}"), Ok(Value::Object(Object::new())));
}

#[test]
fn reads_a_nested_document() {
    let value =
        parse(r#"{"name": "notch", "sizes": [1, 2.5, -3], "open": {"now": false}}"#).unwrap();
    assert_eq!(value.get("name").and_then(Value::as_str), Some("notch"));
    let sizes = value.get("sizes").and_then(Value::as_array).unwrap();
    assert_eq!(sizes.len(), 3);
    assert_eq!(sizes[1].as_f64(), Some(2.5));
    assert_eq!(sizes[2].as_i64(), Some(-3));
    let now = value.get("open").and_then(|open| open.get("now"));
    assert_eq!(now.and_then(Value::as_bool), Some(false));
}

#[test]
fn keys_keep_the_order_of_the_document() {
    let value = parse(r#"{"zebra": 1, "apple": 2, "mango": {"y": 1, "x": 2}}"#).unwrap();
    let object = value.as_object().unwrap();
    assert_eq!(
        object.keys().collect::<Vec<_>>(),
        ["zebra", "apple", "mango"]
    );
    let mango = object.get("mango").and_then(Value::as_object).unwrap();
    assert_eq!(mango.keys().collect::<Vec<_>>(), ["y", "x"]);
}

#[test]
fn whitespace_around_tokens_is_ignored() {
    let value = parse(" \t\r\n{ \"a\" :\n[ 1 ,\t2 ]\r\n} \n").unwrap();
    assert_eq!(
        value.get("a").and_then(Value::as_array).map(<[Value]>::len),
        Some(2)
    );
}

#[test]
fn simple_escapes_are_decoded() {
    assert_eq!(
        string(r#""\" \\ \/ \b \f \n \r \t""#).as_deref(),
        Some("\" \\ / \u{8} \u{c} \n \r \t")
    );
}

#[test]
fn unicode_escapes_are_decoded() {
    assert_eq!(
        string(r#""\u0041\u00e9\u20AC""#).as_deref(),
        Some("A\u{e9}\u{20ac}")
    );
    assert_eq!(string(r#""\u0000""#).as_deref(), Some("\0"));
}

#[test]
fn surrogate_pairs_become_one_character() {
    assert_eq!(string(r#""\ud834\udd1e""#).as_deref(), Some("\u{1d11e}"));
    assert_eq!(
        string(r#""\uD835\uDC00 end""#).as_deref(),
        Some("\u{1d400} end")
    );
    assert_eq!(string(r#""\udbff\udfff""#).as_deref(), Some("\u{10ffff}"));
}

#[test]
fn text_beyond_ascii_passes_through_unchanged() {
    let text = "\"caf\u{e9} \u{4e2d}\u{6587} \u{1d11e}\"";
    assert_eq!(
        string(text).as_deref(),
        Some("caf\u{e9} \u{4e2d}\u{6587} \u{1d11e}")
    );
}

#[test]
fn numbers_keep_their_exact_text() {
    for text in [
        "0",
        "-0",
        "7",
        "-12",
        "3.25",
        "0.000001",
        "1e10",
        "1E+10",
        "2.5e-7",
        "12345678901234567890123456789012345678901234567890",
        "0.1234567890123456789012345678901234567890",
        "1e400",
        "-1.7976931348623157e308",
    ] {
        let value = parse(text).unwrap();
        assert_eq!(value.as_number().map(Number::as_str), Some(text));
    }
}

#[test]
fn large_and_fractional_numbers_read_correctly() {
    assert_eq!(
        parse("9223372036854775807").unwrap().as_i64(),
        Some(i64::MAX)
    );
    assert_eq!(
        parse("-9223372036854775808").unwrap().as_i64(),
        Some(i64::MIN)
    );
    assert_eq!(parse("9223372036854775808").unwrap().as_i64(), None);
    assert_eq!(
        parse("18446744073709551615").unwrap().as_u64(),
        Some(u64::MAX)
    );
    assert_eq!(parse("18446744073709551616").unwrap().as_u64(), None);
    assert_eq!(
        parse("18446744073709551616").unwrap().as_f64(),
        Some(1.844_674_407_370_955_2e19)
    );
    assert_eq!(parse("0.1").unwrap().as_f64(), Some(0.1));
    assert_eq!(parse("1.5e3").unwrap().as_f64(), Some(1500.0));
    assert_eq!(parse("5e-324").unwrap().as_f64(), Some(5e-324));
    assert_eq!(parse("1e400").unwrap().as_f64(), None);
}

#[test]
fn the_same_key_in_different_objects_is_fine() {
    let value = parse(r#"{"a": {"a": 1}, "b": [{"a": 2}, {"a": 3}]}"#).unwrap();
    assert_eq!(value.lookup("b.1.a").and_then(Value::as_i64), Some(3));
}

#[test]
fn nesting_up_to_the_limit_is_read() {
    let deep = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
    assert!(parse(&deep).is_ok());
    let objects = format!("{}1{}", "{\"a\":".repeat(MAX_DEPTH), "}".repeat(MAX_DEPTH));
    assert!(parse(&objects).is_ok());
}

#[test]
fn bytes_of_a_valid_file_are_read() {
    let value = parse_bytes("{\"naam\": \"caf\u{e9}\"}".as_bytes()).unwrap();
    assert_eq!(value.get("naam").and_then(Value::as_str), Some("caf\u{e9}"));
}
