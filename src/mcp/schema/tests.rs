use super::*;

const FIELDS: &[Field] = &[
    Field {
        name: "title",
        kind: Kind::Text { max_chars: 10 },
        required: true,
        about: "The title.",
    },
    Field {
        name: "body",
        kind: Kind::Text { max_chars: 20 },
        required: false,
        about: "The body.",
    },
    Field {
        name: "state",
        kind: Kind::Choice(&["on", "off"]),
        required: false,
        about: "The state.",
    },
    Field {
        name: "count",
        kind: Kind::Whole { min: 2, max: 9 },
        required: false,
        about: "How many.",
    },
    Field {
        name: "options",
        kind: Kind::Texts {
            min: 2,
            max: 3,
            max_chars: 5,
        },
        required: false,
        about: "The options.",
    },
    Field {
        name: "id",
        kind: Kind::Name,
        required: false,
        about: "The id.",
    },
    Field {
        name: "data",
        kind: Kind::Data { max_bytes: 30 },
        required: false,
        about: "The data.",
    },
];

fn arguments(text: &str) -> Object {
    match json::parse(text).unwrap() {
        Value::Object(object) => object,
        other => panic!("not an object: {other:?}"),
    }
}

fn verdict(text: &str) -> Result<(), String> {
    check(FIELDS, &arguments(text))
}

#[test]
fn the_schema_lists_every_argument_and_allows_no_other() {
    let schema = json::to_compact(&input_schema(FIELDS));
    assert_eq!(
        schema,
        concat!(
            r#"{"type":"object","properties":{"#,
            r#""title":{"type":"string","minLength":1,"maxLength":10,"description":"The title."},"#,
            r#""body":{"type":"string","maxLength":20,"description":"The body."},"#,
            r#""state":{"type":"string","enum":["on","off"],"description":"The state."},"#,
            r#""count":{"type":"integer","minimum":2,"maximum":9,"description":"How many."},"#,
            r#""options":{"type":"array","items":{"type":"string","minLength":1,"maxLength":5},"#,
            r#""minItems":2,"maxItems":3,"description":"The options."},"#,
            r#""id":{"type":"string","pattern":"^[a-z0-9][a-z0-9_-]{0,39}$","description":"The id."},"#,
            r#""data":{"type":"object","description":"The data."}},"#,
            r#""required":["title"],"additionalProperties":false}"#
        )
    );
}

#[test]
fn a_tool_without_arguments_takes_only_an_empty_object() {
    assert_eq!(
        json::to_compact(&input_schema(&[])),
        r#"{"type":"object","properties":{},"additionalProperties":false}"#
    );
    assert_eq!(check(&[], &arguments("{}")), Ok(()));
    assert!(check(&[], &arguments(r#"{"anything":1}"#)).is_err());
}

#[test]
fn arguments_within_the_rules_pass() {
    assert_eq!(verdict(r#"{"title":"Hi"}"#), Ok(()));
    assert_eq!(
        verdict(
            r#"{"title":"0123456789","body":"","state":"off","count":9,
                "options":["a","bb","ccccc"],"id":"my-id_2","data":{"k":[1,2,3]}}"#
        ),
        Ok(())
    );
}

#[test]
fn an_argument_that_is_not_declared_is_refused() {
    for extra in [
        "path",
        "file",
        "clipboard",
        "command",
        "Title",
        "title ",
        "",
    ] {
        let text = format!(r#"{{"title":"Hi","{extra}":"x"}}"#);
        let error = verdict(&text).unwrap_err();
        assert!(error.starts_with("There is no argument"), "{error}");
    }
    let long = format!(r#"{{"title":"Hi","{}":1}}"#, "k".repeat(5_000));
    assert!(verdict(&long).unwrap_err().len() < 200);
}

#[test]
fn a_required_argument_must_be_there_and_say_something() {
    assert_eq!(
        verdict("{}"),
        Err("The argument \"title\" is missing.".to_owned())
    );
    for blank in ["\"\"", "\"   \"", "\"\\n\\t\""] {
        let text = format!(r#"{{"title":{blank}}}"#);
        assert_eq!(
            verdict(&text),
            Err("\"title\" must not be empty.".to_owned())
        );
    }
}

#[test]
fn every_kind_refuses_the_wrong_type() {
    for (key, wrong) in [
        ("title", "7"),
        ("title", "null"),
        ("title", "[\"Hi\"]"),
        ("body", "{}"),
        ("state", "\"maybe\""),
        ("state", "true"),
        ("state", "\"ON\""),
        ("count", "\"3\""),
        ("count", "3.5"),
        ("count", "-3"),
        ("count", "1"),
        ("count", "10"),
        ("count", "99999999999999999999999999"),
        ("options", "\"a,b\""),
        ("options", "[\"a\"]"),
        ("options", "[\"a\",\"b\",\"c\",\"d\"]"),
        ("options", "[\"a\",2]"),
        ("options", "[\"a\",\"\"]"),
        ("options", "[\"a\",\"toolong\"]"),
        ("id", "\"Has Space\""),
        ("id", "\"../x\""),
        ("id", "\"\""),
        ("id", "7"),
        ("data", "[]"),
        ("data", "\"{}\""),
        ("data", "null"),
        ("data", "{\"k\":\"0123456789012345678901234567890\"}"),
    ] {
        let mut text = format!(r#"{{"title":"Hi","{key}":{wrong}}}"#);
        if key == "title" {
            text = format!(r#"{{"title":{wrong}}}"#);
        }
        let error = verdict(&text).unwrap_err();
        assert!(error.contains(key), "{text}: {error}");
        assert!(error.ends_with('.'), "{error}");
    }
}

#[test]
fn length_counts_characters_not_bytes() {
    let ten = "\u{e9}".repeat(10);
    assert_eq!(verdict(&format!(r#"{{"title":"{ten}"}}"#)), Ok(()));
    assert_eq!(
        verdict(&format!(r#"{{"title":"{ten}x"}}"#)),
        Err("\"title\" is longer than 10 characters.".to_owned())
    );
}

#[test]
fn values_are_read_back_with_plain_defaults() {
    let given = arguments(r#"{"title":"Hi","count":4,"options":["a","b"]}"#);
    assert_eq!(text(&given, "title"), "Hi");
    assert_eq!(text(&given, "body"), "");
    assert_eq!(whole(&given, "count"), Some(4));
    assert_eq!(whole(&given, "missing"), None);
    assert_eq!(texts(&given, "options"), ["a", "b"]);
    assert!(texts(&given, "missing").is_empty());
}
