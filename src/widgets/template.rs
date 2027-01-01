//! Text with `{{path.to.value}}` placeholders.
//!
//! A template is plain text in which a placeholder names a value by its
//! dotted path in the widget's data, and may pass it through one filter:
//! `{{current.temp | fixed:1}}`. That is the whole language. There are no
//! expressions, no conditions and no loops, so a template cannot compute,
//! only show.
//!
//! `{{param.name}}` is different: it is filled in once, while the widget is
//! read, from the widget's own parameters. Links and addresses take
//! parameters only, never data, so what a server answers cannot decide
//! where the app connects or what a button opens.
//!
//! A value that is missing, or that is not what its filter takes, shows as
//! a dash. Rendering cannot fail.

mod format;
mod params;

pub use params::Params;

use crate::json::Value;
use crate::strings::{Lang, Text};
use crate::theme::widgets::{
    DECIMALS_MAX, PATH_MAX_CHARS, PATH_MAX_PARTS, RENDER_MAX_CHARS, TEMPLATE_VALUES_MAX,
    VALUE_MAX_CHARS,
};

const OPEN: &str = "{{";
const CLOSE: &str = "}}";
/// A placeholder starting with this names a parameter of the widget.
const PARAM_PREFIX: &str = "param.";
/// Marks text that was cut off.
const ELLIPSIS: char = '\u{2026}';

/// Why a text is not a template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateError {
    /// A `{{` without its `}}`.
    Unclosed,
    BadPath,
    UnknownFilter,
    /// A filter with a value it does not take, such as `fixed:many`.
    BadArgument,
    UnknownParam,
    /// More placeholders than [`TEMPLATE_VALUES_MAX`].
    TooMany,
    /// A filter on a parameter. Parameters are text, filters format numbers.
    ParamFilter,
    /// A data placeholder where only parameters may stand.
    DataHere,
}

impl TemplateError {
    /// The sentence for this error. It follows the path of the field.
    pub const fn text(self) -> Text {
        match self {
            Self::Unclosed => Text::TemplateUnclosed,
            Self::BadPath => Text::TemplateBadPath,
            Self::UnknownFilter => Text::TemplateUnknownFilter,
            Self::BadArgument => Text::TemplateBadArgument,
            Self::UnknownParam => Text::TemplateUnknownParam,
            Self::TooMany => Text::TemplateTooMany,
            Self::ParamFilter => Text::TemplateParamFilter,
            Self::DataHere => Text::TemplateDataHere,
        }
    }
}

/// How a number is shown. The set is closed on purpose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// No filter: text as it is, numbers with at most two decimals.
    Plain,
    /// `fixed:2`: this many decimals, always.
    Fixed(u8),
    /// `compact`: 12300 becomes 12.3k.
    Compact,
    /// `percent:1`: a share of one as a percentage, 0.425 becomes 42.5%.
    Percent(u8),
    /// `degrees:1`: degrees Celsius in the unit the user's region has.
    Degrees(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    Value { path: String, filter: Filter },
}

/// A text that has been checked and is ready to be filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    parts: Vec<Part>,
}

/// A template filled in with data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rendered {
    pub text: String,
    /// At least one value was missing and shows as a dash.
    pub missing: bool,
}

impl Template {
    /// Checks `text` and fills in its parameters.
    pub fn parse(text: &str, params: &Params) -> Result<Self, TemplateError> {
        let mut parts = Vec::new();
        let mut literal = String::new();
        for piece in pieces(text, params)? {
            match piece {
                Piece::Literal(text) | Piece::Param(text) => literal.push_str(text),
                Piece::Value { path, filter } => {
                    if !literal.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut literal)));
                    }
                    parts.push(Part::Value {
                        path: path.to_owned(),
                        filter,
                    });
                }
            }
        }
        if !literal.is_empty() {
            parts.push(Part::Text(literal));
        }
        Ok(Self { parts })
    }

    /// Whether the text shows anything from the widget's data.
    pub fn uses_data(&self) -> bool {
        self.parts
            .iter()
            .any(|part| matches!(part, Part::Value { .. }))
    }

    /// Whether it shows a number of degrees, in the unit of the region.
    pub fn in_degrees(&self) -> bool {
        let degrees = |part: &Part| {
            matches!(
                part,
                Part::Value {
                    filter: Filter::Degrees(_),
                    ..
                }
            )
        };
        self.parts.iter().any(degrees)
    }

    /// Fills the template in. Without data every value is missing.
    pub fn render(&self, data: Option<&Value>, lang: Lang) -> Rendered {
        self.render_in(data, lang, false)
    }

    /// The same, with temperatures in Fahrenheit when `fahrenheit`.
    pub fn render_in(&self, data: Option<&Value>, lang: Lang, fahrenheit: bool) -> Rendered {
        let mut text = String::new();
        let mut missing = false;
        for part in &self.parts {
            match part {
                Part::Text(literal) => text.push_str(literal),
                Part::Value { path, filter } => {
                    let found = data.and_then(|data| data.lookup(path));
                    match found.and_then(|value| show(value, *filter, lang, fahrenheit)) {
                        Some(shown) => text.push_str(&shown),
                        None => {
                            missing = true;
                            text.push_str(Text::WidgetNoValue.get(lang));
                        }
                    }
                }
            }
        }
        Rendered {
            text: clip(&text, RENDER_MAX_CHARS),
            missing,
        }
    }
}

/// Fills the parameters into a text that may hold nothing else, such as a
/// date. Data placeholders are refused.
pub fn fill(text: &str, params: &Params) -> Result<String, TemplateError> {
    fill_with(text, params, |value, out| out.push_str(value))
}

/// Fills the parameters into a link. Each value is percent-encoded, so a
/// parameter can add to a path or a query but never change the server or
/// start a new part of the address.
pub fn fill_url(text: &str, params: &Params) -> Result<String, TemplateError> {
    fill_with(text, params, |value, out| {
        for byte in value.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                out.push(char::from(byte));
            } else {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    })
}

fn fill_with(
    text: &str,
    params: &Params,
    mut add: impl FnMut(&str, &mut String),
) -> Result<String, TemplateError> {
    let mut out = String::new();
    for piece in pieces(text, params)? {
        match piece {
            Piece::Literal(text) => out.push_str(text),
            Piece::Param(value) => add(value, &mut out),
            Piece::Value { .. } => return Err(TemplateError::DataHere),
        }
    }
    Ok(out)
}

/// The path, when `text` is exactly one data placeholder without a filter.
/// This is how a bar, a ring or a chart names the number it shows.
pub fn single_path(text: &str, params: &Params) -> Result<Option<String>, TemplateError> {
    let pieces = pieces(text.trim(), params)?;
    Ok(match pieces.as_slice() {
        [
            Piece::Value {
                path,
                filter: Filter::Plain,
            },
        ] => Some((*path).to_owned()),
        _ => None,
    })
}

/// Whether a character may stand in a widget's text. Control characters
/// and the invisible marks that reorder or hide text are kept out, so a
/// label always reads the way it was written.
pub fn is_plain(character: char) -> bool {
    !character.is_control()
        && !matches!(
            character,
            '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{2069}'
                | '\u{feff}'
        )
}

enum Piece<'a> {
    Literal(&'a str),
    /// The value of a parameter.
    Param(&'a str),
    Value {
        path: &'a str,
        filter: Filter,
    },
}

fn pieces<'a>(text: &'a str, params: &'a Params) -> Result<Vec<Piece<'a>>, TemplateError> {
    let mut found = Vec::new();
    let mut placeholders = 0;
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        if start > 0 {
            found.push(Piece::Literal(&rest[..start]));
        }
        let after = &rest[start + OPEN.len()..];
        let end = after.find(CLOSE).ok_or(TemplateError::Unclosed)?;
        placeholders += 1;
        if placeholders > TEMPLATE_VALUES_MAX {
            return Err(TemplateError::TooMany);
        }
        found.push(placeholder(&after[..end], params)?);
        rest = &after[end + CLOSE.len()..];
    }
    if !rest.is_empty() {
        found.push(Piece::Literal(rest));
    }
    Ok(found)
}

fn placeholder<'a>(inner: &'a str, params: &'a Params) -> Result<Piece<'a>, TemplateError> {
    let (path, filter) = match inner.split_once('|') {
        Some((path, filter)) => (path.trim(), Some(filter.trim())),
        None => (inner.trim(), None),
    };
    if let Some(name) = path.strip_prefix(PARAM_PREFIX) {
        if filter.is_some() {
            return Err(TemplateError::ParamFilter);
        }
        return params
            .get(name)
            .map(Piece::Param)
            .ok_or(TemplateError::UnknownParam);
    }
    if !is_path(path) {
        return Err(TemplateError::BadPath);
    }
    Ok(Piece::Value {
        path,
        filter: filter.map_or(Ok(Filter::Plain), parse_filter)?,
    })
}

/// Whether `path` is one to twelve names separated by dots. A name is made
/// of ASCII letters, digits, `_` and `-`; a number picks from a list.
fn is_path(path: &str) -> bool {
    let name = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    };
    path.len() <= PATH_MAX_CHARS
        && path.split('.').count() <= PATH_MAX_PARTS
        && path.split('.').all(name)
}

fn parse_filter(text: &str) -> Result<Filter, TemplateError> {
    let (name, argument) = match text.split_once(':') {
        Some((name, argument)) => (name.trim(), Some(argument.trim())),
        None => (text, None),
    };
    let decimals = || match argument {
        None => Ok(0),
        Some(digits) => digits
            .parse::<u8>()
            .ok()
            .filter(|count| *count <= DECIMALS_MAX && digits.bytes().all(|b| b.is_ascii_digit()))
            .ok_or(TemplateError::BadArgument),
    };
    match name {
        "fixed" => decimals().map(Filter::Fixed),
        "percent" => decimals().map(Filter::Percent),
        "compact" if argument.is_none() => Ok(Filter::Compact),
        "compact" => Err(TemplateError::BadArgument),
        "degrees" => decimals().map(Filter::Degrees),
        _ => Err(TemplateError::UnknownFilter),
    }
}

/// Fahrenheit for a degree Celsius, and where its scale has Celsius' zero.
const FAHRENHEIT_STEP: f64 = 1.8;
const FAHRENHEIT_ZERO: f64 = 32.0;

fn show(value: &Value, filter: Filter, lang: Lang, fahrenheit: bool) -> Option<String> {
    match (value, filter) {
        (Value::Number(number), filter) => {
            let number = number.as_f64()?;
            match filter {
                Filter::Plain => format::plain(number, lang),
                Filter::Fixed(decimals) => format::fixed(number, decimals, lang),
                Filter::Compact => format::compact(number, lang),
                Filter::Percent(decimals) => format::percent(number, decimals, lang),
                Filter::Degrees(decimals) if fahrenheit => {
                    let number = number * FAHRENHEIT_STEP + FAHRENHEIT_ZERO;
                    format::fixed(number, decimals, lang)
                }
                Filter::Degrees(decimals) => format::fixed(number, decimals, lang),
            }
        }
        (Value::String(text), Filter::Plain) => Some(clip(&tidy(text), VALUE_MAX_CHARS)),
        (Value::Bool(true), Filter::Plain) => Some(Text::WidgetYes.get(lang).to_owned()),
        (Value::Bool(false), Filter::Plain) => Some(Text::WidgetNo.get(lang).to_owned()),
        _ => None,
    }
}

/// Text from a server, made fit to show: line breaks become spaces and
/// whatever [`is_plain`] keeps out is dropped.
fn tidy(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '\n' | '\r' | '\t' => ' ',
            other => other,
        })
        .filter(|character| is_plain(*character))
        .collect()
}

/// At most `max` characters of `text`, the last one an ellipsis when
/// something was cut off.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut clipped: String = text.chars().take(max.saturating_sub(1)).collect();
    clipped.push(ELLIPSIS);
    clipped
}

#[cfg(test)]
mod tests;
