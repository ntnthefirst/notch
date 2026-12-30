//! Every kind of element, whole and with a field too many or too few.

use super::{by_schema, by_validator};
use crate::json::{self, Value};
use crate::widgets::model::Accent;

/// One of each kind of element, and what may not be left out of it.
const KINDS: &[(&str, &[&str])] = &[
    (
        r#"{"type":"text","text":"a","style":"heading","lines":2}"#,
        &["text"],
    ),
    (
        r#"{"type":"stat","label":"a","value":"1","unit":"h"}"#,
        &["value"],
    ),
    (
        r#"{"type":"progress","label":"a","value":1,"max":2}"#,
        &["value"],
    ),
    (r#"{"type":"ring","text":"a","value":1}"#, &["value"]),
    (
        r#"{"type":"list","items":[{"label":"a","value":"1"}]}"#,
        &["items"],
    ),
    (
        r#"{"type":"chart","values":[1,2],"kind":"bars","min":0,"max":3}"#,
        &["values"],
    ),
    (
        r#"{"type":"button","label":"a","open":"https://example.com/"}"#,
        &["label", "open"],
    ),
    (
        r#"{"type":"button","label":"a","action":"go"}"#,
        &["label", "action"],
    ),
    (
        r#"{"type":"row","items":[{"type":"text","text":"a"}]}"#,
        &["items"],
    ),
];

#[test]
fn every_kind_of_element_in_every_look_passes_both() {
    for size in ["small", "medium", "large"] {
        for accent in Accent::ALL {
            let accent = format!("{accent:?}").to_lowercase();
            for (kind, _) in KINDS {
                let text = format!(
                    r#"{{"id":"a","title":"A","size":"{size}","accent":"{accent}","elements":[{kind}]}}"#
                );
                assert_eq!(by_schema(&text), Ok(()), "{text}");
                assert_eq!(by_validator(&text), Ok(()), "{text}");
            }
        }
    }
}

#[test]
fn a_field_too_many_or_too_few_is_refused_by_both() {
    for (kind, required) in KINDS {
        let Ok(Value::Object(fields)) = json::parse(kind) else {
            panic!("an object: {kind}");
        };
        let without = required.iter().map(|gone| {
            let mut left = fields.clone();
            left.remove(gone);
            Value::Object(left)
        });
        let mut extra = fields.clone();
        extra.insert("extra", true);
        let extra = Value::Object(extra);
        for element in without.chain([extra]) {
            let element = json::to_compact(&element);
            let text = format!(r#"{{"id":"a","title":"A","elements":[{element}]}}"#);
            assert!(by_schema(&text).is_err(), "the schema takes {text}");
            assert!(by_validator(&text).is_err(), "the validator takes {text}");
        }
    }
}
