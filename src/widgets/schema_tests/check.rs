//! A small JSON Schema checker, for the keywords the widget schema uses.
//!
//! `pattern` is not checked: it would take a regular expression engine,
//! and the tests do not lean on it. Any other keyword this does not know
//! fails the check, so the schema cannot grow a rule that goes untested.

use crate::json::Value;

/// Keywords that describe and do not constrain, plus `pattern`.
const UNCHECKED: [&str; 6] = [
    "$schema",
    "$defs",
    "title",
    "description",
    "pattern",
    "$comment",
];

/// Checks `value` against `schema`, a part of the document `root`. The
/// error says what did not hold.
pub(super) fn check(root: &Value, schema: &Value, value: &Value) -> Result<(), String> {
    let rules = schema.as_object().ok_or("a schema must be an object")?;
    for (keyword, rule) in rules.iter() {
        match keyword {
            "$ref" => check(root, resolve(root, rule)?, value)?,
            "type" => kind(rule, value)?,
            "const" => holds(rule == value, "const")?,
            "enum" => holds(items(rule)?.contains(value), "enum")?,
            "oneOf" => {
                let matching = items(rule)?
                    .iter()
                    .filter(|option| check(root, option, value).is_ok())
                    .count();
                holds(matching == 1, &format!("oneOf matched {matching}"))?;
            }
            "minLength" | "maxLength" | "minimum" | "maximum" => size(keyword, rule, value)?,
            "minItems" | "maxItems" | "maxProperties" => size(keyword, rule, value)?,
            "items" => {
                for item in value.as_array().unwrap_or_default() {
                    check(root, rule, item)?;
                }
            }
            "required" | "properties" | "additionalProperties" | "propertyNames" => {
                object(root, rules.get("properties"), keyword, rule, value)?;
            }
            known if UNCHECKED.contains(&known) => {}
            unknown => return Err(format!("the checker does not know \"{unknown}\"")),
        }
    }
    Ok(())
}

fn holds(condition: bool, what: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(what.to_owned())
    }
}

fn items(rule: &Value) -> Result<&[Value], String> {
    rule.as_array()
        .ok_or_else(|| "a list was expected".to_owned())
}

/// Follows a reference such as `#/$defs/label`.
fn resolve<'a>(root: &'a Value, reference: &Value) -> Result<&'a Value, String> {
    let path = reference
        .as_str()
        .and_then(|text| text.strip_prefix("#/"))
        .ok_or("only references inside the document are known")?;
    path.split('/')
        .try_fold(root, |at, key| at.get(key))
        .ok_or_else(|| format!("nothing at {path}"))
}

fn kind(rule: &Value, value: &Value) -> Result<(), String> {
    let wanted = rule.as_str().ok_or("type must be one name")?;
    let whole = value.as_f64().is_some_and(|number| number.fract() == 0.0);
    let matches = match wanted {
        "object" => value.as_object().is_some(),
        "array" => value.as_array().is_some(),
        "string" => value.as_str().is_some(),
        "number" => value.as_number().is_some(),
        "integer" => value.as_number().is_some() && whole,
        "boolean" => value.as_bool().is_some(),
        "null" => value.is_null(),
        other => return Err(format!("the checker does not know the type {other}")),
    };
    holds(matches, &format!("not of type {wanted}"))
}

/// The keywords that compare a length, a count or a number with a limit.
/// Each only applies to values of its own kind.
fn size(keyword: &str, rule: &Value, value: &Value) -> Result<(), String> {
    let limit = rule.as_f64().ok_or("a limit must be a number")?;
    let measured = match keyword {
        "minLength" | "maxLength" => value.as_str().map(|text| text.chars().count() as f64),
        "minItems" | "maxItems" => value.as_array().map(|items| items.len() as f64),
        "maxProperties" => value.as_object().map(|object| object.len() as f64),
        _ => value.as_number().and_then(|number| number.as_f64()),
    };
    let Some(measured) = measured else {
        return Ok(());
    };
    let within = if keyword.starts_with("min") {
        measured >= limit
    } else {
        measured <= limit
    };
    holds(within, keyword)
}

/// The keywords about the fields of an object.
fn object(
    root: &Value,
    properties: Option<&Value>,
    keyword: &str,
    rule: &Value,
    value: &Value,
) -> Result<(), String> {
    let Some(fields) = value.as_object() else {
        return Ok(());
    };
    let declared = |key: &str| properties.and_then(|known| known.get(key));
    match keyword {
        "required" => {
            for key in items(rule)?.iter().filter_map(Value::as_str) {
                holds(fields.contains_key(key), &format!("{key} is required"))?;
            }
        }
        "properties" => {
            for (key, field) in fields.iter() {
                if let Some(schema) = rule.get(key) {
                    check(root, schema, field).map_err(|error| format!("{key}: {error}"))?;
                }
            }
        }
        "propertyNames" => {
            for key in fields.keys() {
                check(root, rule, &Value::from(key))?;
            }
        }
        _ => {
            for (key, field) in fields.iter().filter(|(key, _)| declared(key).is_none()) {
                if rule.as_bool() == Some(false) {
                    return Err(format!("{key} is not a known field"));
                }
                check(root, rule, field).map_err(|error| format!("{key}: {error}"))?;
            }
        }
    }
    Ok(())
}
