//! The arguments of a tool, written down once: the same list makes the
//! JSON schema the client sees and checks what the client sends.
//!
//! The check is strict. An argument that is not in the list is refused, so
//! a tool can never be handed more than it declares.

use crate::ai::text as plain;
use crate::json::{self, Object, Value};
use crate::theme::ai as limits;

/// What an argument may hold.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// One line of text, at most this many characters.
    Text { max_chars: usize },
    /// One of these words.
    Choice(&'static [&'static str]),
    /// A whole number in this range, ends included.
    Whole { min: u64, max: u64 },
    /// A list of short texts.
    Texts {
        min: usize,
        max: usize,
        max_chars: usize,
    },
    /// A plain name: lowercase letters, digits, `-` and `_`.
    Name,
    /// A JSON object of at most this many bytes when written out.
    Data { max_bytes: usize },
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub name: &'static str,
    pub kind: Kind,
    pub required: bool,
    /// For the tool that reads the schema.
    pub about: &'static str,
}

/// The JSON schema for a tool with these arguments.
pub fn input_schema(fields: &[Field]) -> Value {
    let mut properties = Object::new();
    let mut required = Vec::new();
    for field in fields {
        properties.insert(field.name, property(field));
        if field.required {
            required.push(Value::from(field.name));
        }
    }
    let mut schema = Object::new();
    schema.insert("type", "object");
    schema.insert("properties", properties);
    if !required.is_empty() {
        schema.insert("required", required);
    }
    schema.insert("additionalProperties", false);
    Value::Object(schema)
}

fn property(field: &Field) -> Object {
    let mut property = Object::new();
    match field.kind {
        Kind::Text { max_chars } => {
            property.insert("type", "string");
            if field.required {
                property.insert("minLength", 1_u64);
            }
            property.insert("maxLength", max_chars as u64);
        }
        Kind::Choice(words) => {
            property.insert("type", "string");
            let words: Vec<Value> = words.iter().map(|word| Value::from(*word)).collect();
            property.insert("enum", words);
        }
        Kind::Whole { min, max } => {
            property.insert("type", "integer");
            property.insert("minimum", min);
            property.insert("maximum", max);
        }
        Kind::Texts {
            min,
            max,
            max_chars,
        } => {
            let mut items = Object::new();
            items.insert("type", "string");
            items.insert("minLength", 1_u64);
            items.insert("maxLength", max_chars as u64);
            property.insert("type", "array");
            property.insert("items", items);
            property.insert("minItems", min as u64);
            property.insert("maxItems", max as u64);
        }
        Kind::Name => {
            property.insert("type", "string");
            property.insert(
                "pattern",
                format!("^[a-z0-9][a-z0-9_-]{{0,{}}}$", limits::NAME_MAX_CHARS - 1),
            );
        }
        Kind::Data { .. } => {
            property.insert("type", "object");
        }
    }
    property.insert("description", field.about);
    property
}

/// Checks what a client sent against the list. The error is one sentence
/// for the client.
pub fn check(fields: &[Field], arguments: &Object) -> Result<(), String> {
    for key in arguments.keys() {
        if !fields.iter().any(|field| field.name == key) {
            let key = plain::clip(key, limits::NAME_MAX_CHARS);
            return Err(format!("There is no argument \"{key}\"."));
        }
    }
    for field in fields {
        match arguments.get(field.name) {
            Some(value) => check_one(field, value)?,
            None if field.required => {
                return Err(format!("The argument \"{}\" is missing.", field.name));
            }
            None => {}
        }
    }
    Ok(())
}

fn check_one(field: &Field, value: &Value) -> Result<(), String> {
    let name = field.name;
    match field.kind {
        Kind::Text { max_chars } => {
            let text = value
                .as_str()
                .ok_or_else(|| format!("\"{name}\" must be a string."))?;
            check_text(name, text, max_chars, field.required)
        }
        Kind::Choice(words) => match value.as_str() {
            Some(word) if words.contains(&word) => Ok(()),
            _ => Err(format!("\"{name}\" must be one of: {}.", words.join(", "))),
        },
        Kind::Whole { min, max } => match value.as_u64() {
            Some(number) if (min..=max).contains(&number) => Ok(()),
            _ => Err(format!(
                "\"{name}\" must be a whole number from {min} to {max}."
            )),
        },
        Kind::Texts {
            min,
            max,
            max_chars,
        } => {
            let items = value
                .as_array()
                .filter(|items| (min..=max).contains(&items.len()))
                .ok_or_else(|| format!("\"{name}\" must be a list of {min} to {max} strings."))?;
            for item in items {
                let text = item
                    .as_str()
                    .ok_or_else(|| format!("\"{name}\" must be a list of strings."))?;
                check_text(name, text, max_chars, true)?;
            }
            Ok(())
        }
        Kind::Name => match value.as_str().and_then(plain::name) {
            Some(_) => Ok(()),
            None => Err(format!(
                "\"{name}\" must be 1 to {} characters: lowercase letters, digits, - and _.",
                limits::NAME_MAX_CHARS
            )),
        },
        Kind::Data { max_bytes } => match value {
            Value::Object(_) if json::to_compact(value).len() <= max_bytes => Ok(()),
            Value::Object(_) => Err(format!("\"{name}\" is larger than {max_bytes} bytes.")),
            _ => Err(format!("\"{name}\" must be an object.")),
        },
    }
}

fn check_text(name: &str, text: &str, max_chars: usize, needed: bool) -> Result<(), String> {
    if needed && text.trim().is_empty() {
        return Err(format!("\"{name}\" must not be empty."));
    }
    if text.chars().count() > max_chars {
        return Err(format!("\"{name}\" is longer than {max_chars} characters."));
    }
    Ok(())
}

/// The text of an argument that passed [`check`]; empty when left out.
pub fn text<'a>(arguments: &'a Object, name: &str) -> &'a str {
    arguments.get(name).and_then(Value::as_str).unwrap_or("")
}

/// The number in an argument that passed [`check`], when it was given.
pub fn whole(arguments: &Object, name: &str) -> Option<u64> {
    arguments.get(name).and_then(Value::as_u64)
}

/// The texts in a list that passed [`check`].
pub fn texts(arguments: &Object, name: &str) -> Vec<String> {
    arguments
        .get(name)
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

/// The object in an argument that passed [`check`]; empty when left out.
pub fn data(arguments: &Object, name: &str) -> Value {
    arguments
        .get(name)
        .cloned()
        .unwrap_or_else(|| Value::Object(Object::new()))
}

#[cfg(test)]
mod tests;
