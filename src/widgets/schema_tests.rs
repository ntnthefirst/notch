//! The published schema, the guide and the validator must tell one story.

mod check;
mod kinds;

use self::check::check;
use super::layout::{View, layout};
use super::local::checklist::Ticks;
use super::model::Accent;
use super::parse::testing::{element, with};
use super::parse::{Problem, widget_text};
use super::shipped;
use crate::json::{self, Value};
use crate::strings::Lang;
use crate::theme::net::REDIRECTS_MAX;
use crate::theme::widgets as theme;

const SCHEMA: &str = include_str!("../../docs/widget.schema.json");
const GUIDE: &str = include_str!("../../docs/widgets.md");
const INVALID: &str = include_str!("schema_tests/invalid.json");

fn schema() -> Value {
    json::parse(SCHEMA).unwrap()
}

/// What the schema says about a widget file.
fn by_schema(text: &str) -> Result<(), String> {
    let schema = schema();
    check(&schema, &schema, &json::parse(text).unwrap())
}

fn by_validator(text: &str) -> Result<(), Problem> {
    for lang in Lang::ALL {
        widget_text(text, lang)?;
    }
    Ok(())
}

/// The `json` examples in the guide, in order.
fn guide_examples() -> Vec<&'static str> {
    GUIDE
        .split("```json\n")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .collect()
}

#[test]
fn the_shipped_widgets_pass_the_schema_and_the_validator() {
    for shipped in shipped::ALL {
        assert_eq!(by_schema(shipped.json), Ok(()), "{}", shipped.id);
        assert_eq!(by_validator(shipped.json), Ok(()), "{}", shipped.id);
    }
}

#[test]
fn the_invalid_examples_are_refused_by_both() {
    let examples = json::parse(INVALID).unwrap();
    let examples = examples.as_array().unwrap();
    assert!(examples.len() >= 60);
    let mut reasons = Vec::new();
    for example in examples {
        let why = example.get("why").and_then(Value::as_str).unwrap();
        let text = json::to_compact(example.get("widget").unwrap());
        assert!(by_schema(&text).is_err(), "the schema takes: {why}");
        assert!(by_validator(&text).is_err(), "the validator takes: {why}");
        assert!(!reasons.contains(&why), "twice: {why}");
        reasons.push(why);
    }
}

#[test]
fn what_the_schema_cannot_say_the_validator_still_refuses() {
    let row = |inner: &str| format!(r#"{{"type":"row","items":[{inner}]}}"#);
    let text = r#"{"type":"text","text":"x"}"#;
    let many = [row(&[text; 4].join(",")).as_str(); 7].join(",");
    let gaps = [
        with(r#""source":{"type":"https","url":"https://localhost/data"}"#),
        with(r#""source":{"type":"https","url":"https://192.168.1.1/data"}"#),
        with(r#""source":{"type":"https","url":"https://user:pw@example.com/"}"#),
        with(r#""source":{"type":"https","url":"https://example.com/a/../b"}"#),
        with(r#""source":{"type":"https","url":"https://example.com/"},"refresh":60"#),
        with(r#""source":{"type":"checklist"}"#),
        with(r#""source":{"type":"checklist"},"refresh":60"#),
        with(r#""source":{"type":"countdown","to":"tomorrow"}"#),
        with(r#""source":{"type":"countdown","to":"2027-01-01","from":"2028-01-01"}"#),
        with(r#""refresh":60"#),
        with(r#""title":"{{broken""#),
        with(r#""title":"{{param.missing}}""#),
        with(r#""title":"{{needs.a.source}}""#),
        with(r#""title":"a\u202eb""#),
        element(r#"{"type":"stat","value":"{{a | shout}}"}"#),
        element(r#"{"type":"list","items":[{"label":"x","check":"a"}]}"#),
        element(r#"{"type":"chart","values":[1,2],"min":5,"max":5}"#),
        element(&row(&row(&row(text)))),
        element(&many),
    ];
    for gap in gaps {
        assert_eq!(by_schema(&gap), Ok(()), "{gap}");
        assert!(by_validator(&gap).is_err(), "{gap}");
    }
}

/// The number in the schema at this path, with `/` between the keys.
fn limit(path: &str) -> f64 {
    let schema = schema();
    path.split('/')
        .try_fold(&schema, |at, key| match at {
            Value::Array(items) => items.get(key.parse::<usize>().ok()?),
            other => other.get(key),
        })
        .and_then(Value::as_f64)
        .unwrap_or_else(|| panic!("no number at {path}"))
}

#[test]
fn the_limits_of_a_widget_in_the_schema_are_those_of_the_validator() {
    let text = |name: &str| limit(&format!("$defs/{name}/oneOf/0/maxLength"));
    let seconds = |ms: u64| (ms / 1000) as f64;
    let expected = [
        ("properties/id/maxLength", theme::ID_MAX_CHARS as f64),
        ("properties/$schema/maxLength", theme::URL_MAX_CHARS as f64),
        ("properties/elements/maxItems", theme::ELEMENTS_MAX as f64),
        ("properties/params/maxProperties", theme::PARAMS_MAX as f64),
        (
            "properties/refresh/minimum",
            seconds(theme::LOCAL_REFRESH_MIN_MS),
        ),
        ("properties/refresh/maximum", seconds(theme::REFRESH_MAX_MS)),
        ("$defs/name/maxLength", theme::NAME_MAX_CHARS as f64),
        ("$defs/amount/oneOf/0/maximum", theme::AMOUNT_MAX),
        ("$defs/amount/oneOf/0/minimum", -theme::AMOUNT_MAX),
    ];
    for (path, in_validator) in expected {
        assert_eq!(limit(path), in_validator, "{path}");
    }
    assert_eq!(
        limit("properties/params/additionalProperties/maxLength"),
        theme::PARAM_VALUE_MAX_CHARS as f64
    );
    assert_eq!(
        limit("$defs/source/oneOf/0/properties/url/maxLength"),
        theme::URL_MAX_CHARS as f64
    );
    assert_eq!(text("title"), theme::TITLE_MAX_CHARS as f64);
    assert_eq!(text("label"), theme::LABEL_MAX_CHARS as f64);
    assert_eq!(text("unit"), theme::UNIT_MAX_CHARS as f64);
    assert_eq!(text("text"), theme::TEXT_MAX_CHARS as f64);
}

#[test]
fn the_limits_of_the_elements_in_the_schema_are_those_of_the_validator() {
    // The number is the place of the element in the schema's list.
    let expected = [
        (0, "lines/maximum", theme::TEXT_LINES_MAX as f64),
        (2, "max/minimum", theme::SCALE_MIN),
        (2, "max/maximum", theme::AMOUNT_MAX),
        (3, "max/minimum", theme::SCALE_MIN),
        (3, "max/maximum", theme::AMOUNT_MAX),
        (4, "items/maxItems", theme::LIST_ITEMS_MAX as f64),
        (5, "values/oneOf/0/maxItems", theme::CHART_POINTS_MAX as f64),
        (5, "min/minimum", -theme::AMOUNT_MAX),
        (5, "max/maximum", theme::AMOUNT_MAX),
        (6, "open/maxLength", theme::URL_MAX_CHARS as f64),
        (8, "items/maxItems", theme::ROW_ITEMS_MAX as f64),
    ];
    for (kind, rest, in_validator) in expected {
        let path = format!("$defs/element/oneOf/{kind}/properties/{rest}");
        assert_eq!(limit(&path), in_validator, "{path}");
    }
}

#[test]
fn every_word_the_schema_offers_is_one_the_validator_takes() {
    let schema = schema();
    let words = |path: &[&str]| -> Vec<String> {
        let list = path
            .iter()
            .try_fold(&schema, |at, key| at.get(key))
            .unwrap();
        let list = list.as_array().unwrap().iter();
        list.map(|word| word.as_str().unwrap().to_owned()).collect()
    };
    let sizes = words(&["properties", "size", "enum"]);
    assert_eq!(sizes.len(), 3);
    for size in sizes {
        assert_eq!(by_validator(&with(&format!(r#""size":"{size}""#))), Ok(()));
    }
    let accents = words(&["properties", "accent", "enum"]);
    assert_eq!(accents.len(), Accent::ALL.len());
    for accent in accents {
        let text = with(&format!(r#""accent":"{accent}""#));
        assert_eq!(by_validator(&text), Ok(()), "{accent}");
    }
    let kinds = schema
        .get("$defs")
        .and_then(|defs| defs.get("element"))
        .unwrap();
    let kinds = kinds.get("oneOf").and_then(Value::as_array).unwrap();
    let mut names: Vec<&str> = kinds
        .iter()
        .filter_map(|kind| kind.get("properties")?.get("type")?.get("const")?.as_str())
        .collect();
    names.dedup();
    assert_eq!(
        names,
        [
            "text", "stat", "progress", "ring", "list", "chart", "button", "row"
        ]
    );
}

#[test]
fn the_examples_in_the_guide_are_valid_and_fit_their_card() {
    let examples = guide_examples();
    assert_eq!(examples.len(), 7);
    for example in examples {
        assert_eq!(by_schema(example), Ok(()), "{example}");
        assert_eq!(by_validator(example), Ok(()), "{example}");
        let widget = widget_text(example, Lang::En).unwrap();
        let ticks = Ticks::default();
        let view = View {
            data: None,
            ticks: &ticks,
            lang: Lang::En,
            fahrenheit: false,
        };
        assert_eq!(layout(&widget, &view).hidden, 0, "{example}");
    }
}

#[test]
fn the_guide_names_everything_a_widget_can_use() {
    let schema = schema();
    let fields = schema.get("properties").and_then(Value::as_object).unwrap();
    for field in fields.keys() {
        assert!(GUIDE.contains(&format!("`{field}`")), "{field}");
    }
    let words = [
        "small",
        "medium",
        "large",
        "blue",
        "teal",
        "green",
        "amber",
        "orange",
        "red",
        "pink",
        "purple",
        "text",
        "stat",
        "progress",
        "ring",
        "list",
        "chart",
        "button",
        "row",
        "body",
        "caption",
        "heading",
        "line",
        "bars",
        "https",
        "system",
        "countdown",
        "checklist",
        "fixed",
        "compact",
        "percent",
        "open",
        "action",
        "check",
        "nl",
        "en",
    ];
    for word in words {
        assert!(GUIDE.contains(&format!("`{word}`")), "{word}");
    }
}

#[test]
fn the_limits_the_guide_states_are_the_ones_that_hold() {
    let stated = [
        (theme::WIDGETS_MAX, "There can be 32 widgets"),
        (theme::FILE_MAX_BYTES / 1024, "a file can be 32 KiB"),
        (theme::ELEMENTS_TOTAL_MAX, "more than 32 elements in total"),
        (theme::TEMPLATE_VALUES_MAX, "A text can hold up to 8 values"),
        (theme::RESPONSE_MAX_BYTES / 1024, "JSON of at most 256 KiB"),
        (REDIRECTS_MAX, "Up to 3 redirects are followed"),
        (theme::URL_MAX_CHARS, "is at most 512 characters"),
        (theme::ID_MAX_CHARS, "at most 40 characters. |"),
        (theme::PARAMS_MAX, "Up to 8 named values"),
        (theme::PARAM_VALUE_MAX_CHARS, "of at most 64 characters"),
        (theme::CHART_POINTS_MAX, "are 1 to 120 numbers"),
        (theme::NAME_MAX_CHARS, "most 32 characters."),
    ];
    for (number, what) in stated {
        assert!(what.contains(&number.to_string()), "{what}");
        assert!(GUIDE.contains(what), "the guide no longer says: {what}");
    }
}

#[test]
fn the_guide_shows_numbers_the_way_the_app_writes_them() {
    let show = |template: &str, data: &str, lang: Lang| {
        let text = element(&format!(r#"{{"type":"text","text":"{template}"}}"#));
        let widget = widget_text(&text, lang).unwrap();
        let data = json::parse(data).unwrap();
        let ticks = Ticks::default();
        let view = View {
            data: Some(&data),
            ticks: &ticks,
            lang,
            fahrenheit: false,
        };
        match &layout(&widget, &view).items[1] {
            super::layout::Item::Text(run) => run.text.clone(),
            other => panic!("unexpected {other:?}"),
        }
    };
    assert_eq!(
        show("{{temp | fixed:1}}", r#"{"temp":12.34}"#, Lang::En),
        "12.3"
    );
    assert_eq!(
        show("{{temp | fixed:1}}", r#"{"temp":12.34}"#, Lang::Nl),
        "12,3"
    );
    assert_eq!(
        show("{{temp | fixed}}", r#"{"temp":12.34}"#, Lang::En),
        "12"
    );
    assert_eq!(
        show("{{stars | compact}}", r#"{"stars":104321}"#, Lang::En),
        "104k"
    );
    assert_eq!(
        show("{{stars | compact}}", r#"{"stars":1234567}"#, Lang::En),
        "1.2M"
    );
    assert_eq!(
        show("{{share | percent}}", r#"{"share":0.425}"#, Lang::En),
        "43%"
    );
    assert_eq!(
        show("{{days.0.high}}", r#"{"days":[{"high":9}]}"#, Lang::En),
        "9"
    );
    assert_eq!(show("{{gone}}", "{}", Lang::En), "\u{2014}");
}

#[test]
fn the_checker_checks() {
    let schema = json::parse(
        r##"{"type":"object","required":["a"],"additionalProperties":false,
            "properties":{"a":{"$ref":"#/$defs/short"},"b":{"enum":[1,"x"]},
                          "c":{"type":"array","maxItems":2,"items":{"type":"integer","minimum":0}},
                          "d":{"oneOf":[{"type":"string"},{"maxLength":3}]}},
            "$defs":{"short":{"type":"string","minLength":1,"maxLength":2}}}"##,
    )
    .unwrap();
    let verdict = |text: &str| check(&schema, &schema, &json::parse(text).unwrap()).is_ok();
    assert!(verdict(r#"{"a":"ok"}"#));
    assert!(verdict(r#"{"a":"ok","b":"x","c":[0,7]}"#));
    assert!(!verdict(r#"{}"#));
    assert!(!verdict(r#"[]"#));
    assert!(!verdict(r#"{"a":"long"}"#));
    assert!(!verdict(r#"{"a":""}"#));
    assert!(!verdict(r#"{"a":5}"#));
    assert!(!verdict(r#"{"a":"ok","z":1}"#));
    assert!(!verdict(r#"{"a":"ok","b":2}"#));
    assert!(!verdict(r#"{"a":"ok","c":[0,1,2]}"#));
    assert!(!verdict(r#"{"a":"ok","c":[-1]}"#));
    assert!(!verdict(r#"{"a":"ok","c":[1.5]}"#));
    // A short text matches both options of `d`, a number only the second.
    assert!(!verdict(r#"{"a":"ok","d":"abc"}"#));
    assert!(verdict(r#"{"a":"ok","d":"abcd"}"#));
    assert!(verdict(r#"{"a":"ok","d":5}"#));

    let unknown = json::parse(r#"{"type":"string","format":"uri"}"#).unwrap();
    let error = check(&unknown, &unknown, &Value::from("x")).unwrap_err();
    assert!(error.contains("format"), "{error}");
}
