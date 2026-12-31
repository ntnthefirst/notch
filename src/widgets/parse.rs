//! The validator: from a JSON document to a [`Widget`], or to the first
//! thing that is wrong with it.
//!
//! Strict on purpose. Every field has a type, a range or a length; every
//! list has a longest length; nesting has a depth; the whole file has a
//! size. A field the format does not know is refused, with its path, so a
//! typing mistake never passes for a setting that silently does nothing.
//! Reading stops at the first problem.

mod elements;
mod fields;
mod problem;
mod source;

pub use problem::{Problem, Reason};

use crate::json::{self, ErrorKind, Limits, Value};
use crate::strings::Lang;
use crate::theme::widgets::{
    ELEMENTS_MAX, FILE_MAX_BYTES, PARAM_VALUE_MAX_CHARS, PARAMS_MAX, TITLE_MAX_CHARS, URL_MAX_CHARS,
};

use self::fields::{Fields, check_text, language_index, shown_key};
use super::model::{Accent, Size, Source, Widget, WidgetId, is_name};
use super::template::{Params, Template};

/// The version of the format this validator reads.
pub const FORMAT_VERSION: u64 = 1;

/// Deepest nesting of a widget file. The deepest valid widget needs ten
/// levels: a text per language, in a list item, in a row inside a row.
const FILE_MAX_DEPTH: usize = 16;

const SIZES: [(&str, Size); 3] = [
    ("small", Size::Small),
    ("medium", Size::Medium),
    ("large", Size::Large),
];

const ACCENTS: [(&str, Accent); 8] = [
    ("blue", Accent::Blue),
    ("teal", Accent::Teal),
    ("green", Accent::Green),
    ("amber", Accent::Amber),
    ("orange", Accent::Orange),
    ("red", Accent::Red),
    ("pink", Accent::Pink),
    ("purple", Accent::Purple),
];

/// Reads a widget file. Texts that are given per language come out in
/// `lang`; the other language is checked all the same.
pub fn widget_text(text: &str, lang: Lang) -> Result<Widget, Problem> {
    if text.len() > FILE_MAX_BYTES {
        return Err(Problem::whole(Reason::TooLarge));
    }
    let limits = Limits {
        max_bytes: FILE_MAX_BYTES,
        max_depth: FILE_MAX_DEPTH,
    };
    let value = json::parse_with(text, limits).map_err(|error| {
        Problem::whole(match error.kind {
            ErrorKind::TooLarge => Reason::TooLarge,
            ErrorKind::TooDeep => Reason::TooDeep,
            _ => Reason::NotJson(error.line),
        })
    })?;
    widget(&value, lang)
}

/// Reads a widget from a JSON value that is already in memory.
pub fn widget(value: &Value, lang: Lang) -> Result<Widget, Problem> {
    let mut budget = FILE_MAX_BYTES;
    if !fits(value, &mut budget, 0) {
        return Err(Problem::whole(Reason::TooLarge));
    }
    let mut fields = Fields::open(value, "")?;
    fields.text("$schema", URL_MAX_CHARS)?;
    version(&mut fields)?;
    let id = id(&mut fields)?;
    let params = params(&mut fields)?;
    let source = source::read(&mut fields, &params)?;
    let context = Context {
        params: &params,
        source: source.as_ref(),
        lang,
    };
    let title = context
        .template(&mut fields, "title", TITLE_MAX_CHARS)?
        .ok_or_else(|| fields.fail("title", Reason::Missing))?;
    let size = fields.choice("size", &SIZES)?.unwrap_or(Size::Small);
    let accent = fields.choice("accent", &ACCENTS)?.unwrap_or(Accent::Blue);
    let refresh_ms = source::refresh(&mut fields, source.as_ref())?;
    let items = fields
        .list("elements", ELEMENTS_MAX)?
        .ok_or_else(|| fields.fail("elements", Reason::Missing))?;
    let mut walk = Walk::default();
    let elements = elements::read(items, &fields.at("elements"), &context, 0, &mut walk)?;
    if matches!(source, Some(Source::Checklist)) && walk.checks.is_empty() {
        return Err(fields.fail("source", Reason::NoChecks));
    }
    fields.close()?;
    Ok(Widget {
        id,
        title,
        size,
        accent,
        params,
        source,
        refresh_ms,
        elements,
    })
}

/// What reading a text needs to know about the widget around it.
struct Context<'a> {
    params: &'a Params,
    source: Option<&'a Source>,
    lang: Lang,
}

impl Context<'_> {
    const fn is_checklist(&self) -> bool {
        matches!(self.source, Some(Source::Checklist))
    }

    /// Reads a text as a template. Every language is checked; the one of
    /// the user is kept.
    fn template(
        &self,
        fields: &mut Fields<'_>,
        key: &'static str,
        max: usize,
    ) -> Result<Option<Template>, Problem> {
        let Some(texts) = fields.texts(key, max)? else {
            return Ok(None);
        };
        let mut templates = Vec::with_capacity(texts.len());
        for text in texts {
            let template = Template::parse(text, self.params)
                .map_err(|error| fields.fail(key, Reason::Template(error)))?;
            if template.uses_data() && self.source.is_none() {
                return Err(fields.fail(key, Reason::NeedsSource));
            }
            templates.push(template);
        }
        Ok(Some(templates.swap_remove(language_index(self.lang))))
    }
}

/// What is counted across the whole widget while its elements are read.
#[derive(Default)]
struct Walk {
    elements: usize,
    /// The ticks seen so far. A name may be used once.
    checks: Vec<String>,
}

fn version(fields: &mut Fields<'_>) -> Result<(), Problem> {
    match fields.whole("version", 0, u64::MAX)? {
        Some(version) if version > FORMAT_VERSION => Err(fields.fail("version", Reason::Newer)),
        Some(0) => {
            let only = FORMAT_VERSION as f64;
            Err(fields.fail("version", Reason::Range(only, only)))
        }
        _ => Ok(()),
    }
}

fn id(fields: &mut Fields<'_>) -> Result<WidgetId, Problem> {
    let text = fields
        .need("id")?
        .as_str()
        .ok_or_else(|| fields.fail("id", Reason::NeedsText))?;
    WidgetId::parse(text).ok_or_else(|| fields.fail("id", Reason::BadId))
}

fn params(fields: &mut Fields<'_>) -> Result<Params, Problem> {
    let mut params = Params::new();
    let Some(value) = fields.get("params") else {
        return Ok(params);
    };
    let object = value
        .as_object()
        .ok_or_else(|| fields.fail("params", Reason::NeedsObject))?;
    if object.len() > PARAMS_MAX {
        return Err(fields.fail("params", Reason::TooMany(PARAMS_MAX)));
    }
    for (name, value) in object.iter() {
        let fail = |reason| fields.fail(&format!("params.{}", shown_key(name)), reason);
        if !is_name(name) {
            return Err(fail(Reason::BadName));
        }
        let text = value.as_str().ok_or_else(|| fail(Reason::NeedsText))?;
        check_text(text, PARAM_VALUE_MAX_CHARS).map_err(fail)?;
        params.add(name, text);
    }
    Ok(params)
}

/// The problem of a value given for a parameter the widget does not have.
pub(super) fn unknown_param(name: &str) -> Problem {
    Problem::new(&format!("params.{}", shown_key(name)), Reason::Unknown)
}

/// Whether `value`, written out, stays within `budget` bytes. Counting
/// stops as soon as it does not.
fn fits(value: &Value, budget: &mut usize, depth: usize) -> bool {
    if depth > json::MAX_DEPTH {
        return false;
    }
    match value {
        Value::Null | Value::Bool(_) => spend(budget, 4),
        Value::Number(number) => spend(budget, number.as_str().len()),
        Value::String(text) => spend(budget, text.len() + 2),
        Value::Array(items) => {
            spend(budget, 2 + items.len()) && items.iter().all(|item| fits(item, budget, depth + 1))
        }
        Value::Object(object) => {
            spend(budget, 2 + object.len())
                && object.iter().all(|(key, item)| {
                    spend(budget, key.len() + 3) && fits(item, budget, depth + 1)
                })
        }
    }
}

fn spend(budget: &mut usize, bytes: usize) -> bool {
    match budget.checked_sub(bytes) {
        Some(left) => {
            *budget = left;
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod limit_tests;
#[cfg(test)]
mod local_tests;
#[cfg(test)]
mod script_tests;
#[cfg(test)]
mod source_tests;
#[cfg(test)]
pub(super) mod testing;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod type_tests;
