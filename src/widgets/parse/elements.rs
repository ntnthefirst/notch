//! Reading the elements of a widget.

use crate::json::Value;
use crate::theme::widgets::{
    AMOUNT_MAX, CHART_POINTS_MAX, ELEMENTS_TOTAL_MAX, LABEL_MAX_CHARS, LIST_ITEMS_MAX,
    NAME_MAX_CHARS, ROW_DEPTH_MAX, ROW_ITEMS_MAX, SCALE_MIN, TEXT_LINES_MAX, TEXT_MAX_CHARS,
    UNIT_MAX_CHARS,
};
use crate::widgets::model::{
    Amount, Button, ButtonAction, Chart, ChartKind, Element, List, ListItem, Progress, Ring, Row,
    Series, Stat, TextBlock, TextStyle, is_name,
};
use crate::widgets::source::Purpose;
use crate::widgets::template::single_path;

use super::fields::Fields;
use super::problem::{Problem, Reason};
use super::{Context, Walk, source};

/// The scale of a bar or a ring when the file names none.
const DEFAULT_MAX: f64 = 100.0;

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Stat,
    Progress,
    Ring,
    List,
    Chart,
    Button,
    Row,
}

const KINDS: [(&str, Kind); 8] = [
    ("text", Kind::Text),
    ("stat", Kind::Stat),
    ("progress", Kind::Progress),
    ("ring", Kind::Ring),
    ("list", Kind::List),
    ("chart", Kind::Chart),
    ("button", Kind::Button),
    ("row", Kind::Row),
];

const STYLES: [(&str, TextStyle); 3] = [
    ("body", TextStyle::Body),
    ("caption", TextStyle::Caption),
    ("heading", TextStyle::Heading),
];

const CHARTS: [(&str, ChartKind); 2] = [("line", ChartKind::Line), ("bars", ChartKind::Bars)];

/// Reads a list of elements. `depth` counts the rows around them.
pub(super) fn read(
    items: &[Value],
    path: &str,
    context: &Context<'_>,
    depth: usize,
    walk: &mut Walk,
) -> Result<Vec<Element>, Problem> {
    items
        .iter()
        .enumerate()
        .map(|(index, item)| element(item, &format!("{path}[{index}]"), context, depth, walk))
        .collect()
}

fn element(
    value: &Value,
    path: &str,
    context: &Context<'_>,
    depth: usize,
    walk: &mut Walk,
) -> Result<Element, Problem> {
    walk.elements += 1;
    if walk.elements > ELEMENTS_TOTAL_MAX {
        return Err(Problem::new(path, Reason::TooMany(ELEMENTS_TOTAL_MAX)));
    }
    let mut fields = Fields::open(value, path)?;
    let kind = fields
        .choice("type", &KINDS)?
        .ok_or_else(|| fields.fail("type", Reason::Missing))?;
    let fields = &mut fields;
    let element = match kind {
        Kind::Text => Element::Text(text(fields, context)?),
        Kind::Stat => Element::Stat(stat(fields, context)?),
        Kind::Progress => Element::Progress(progress(fields, context)?),
        Kind::Ring => Element::Ring(ring(fields, context)?),
        Kind::List => Element::List(list(fields, context, walk)?),
        Kind::Chart => Element::Chart(chart(fields, context)?),
        Kind::Button => Element::Button(button(fields, context)?),
        Kind::Row => {
            if depth >= ROW_DEPTH_MAX {
                return Err(Problem::new(path, Reason::TooDeep));
            }
            let items = fields.list("items", ROW_ITEMS_MAX)?;
            let items = required(fields, "items", items)?;
            let items = read(items, &fields.at("items"), context, depth + 1, walk)?;
            Element::Row(Row { items })
        }
    };
    fields.close()?;
    Ok(element)
}

fn required<T>(fields: &Fields<'_>, key: &str, value: Option<T>) -> Result<T, Problem> {
    value.ok_or_else(|| fields.fail(key, Reason::Missing))
}

fn text(fields: &mut Fields<'_>, context: &Context<'_>) -> Result<TextBlock, Problem> {
    let text = context.template(fields, "text", TEXT_MAX_CHARS)?;
    let lines = fields.whole("lines", 1, TEXT_LINES_MAX)?.unwrap_or(1);
    Ok(TextBlock {
        text: required(fields, "text", text)?,
        style: fields.choice("style", &STYLES)?.unwrap_or(TextStyle::Body),
        lines: u8::try_from(lines).unwrap_or(1),
    })
}

fn stat(fields: &mut Fields<'_>, context: &Context<'_>) -> Result<Stat, Problem> {
    let value = context.template(fields, "value", LABEL_MAX_CHARS)?;
    Ok(Stat {
        value: required(fields, "value", value)?,
        label: context.template(fields, "label", LABEL_MAX_CHARS)?,
        unit: context.template(fields, "unit", UNIT_MAX_CHARS)?,
    })
}

fn progress(fields: &mut Fields<'_>, context: &Context<'_>) -> Result<Progress, Problem> {
    Ok(Progress {
        value: amount(fields, context)?,
        max: scale(fields)?,
        label: context.template(fields, "label", LABEL_MAX_CHARS)?,
        text: context.template(fields, "text", LABEL_MAX_CHARS)?,
    })
}

fn ring(fields: &mut Fields<'_>, context: &Context<'_>) -> Result<Ring, Problem> {
    Ok(Ring {
        value: amount(fields, context)?,
        max: scale(fields)?,
        label: context.template(fields, "label", LABEL_MAX_CHARS)?,
        text: context.template(fields, "text", LABEL_MAX_CHARS)?,
    })
}

/// Reads `value`: a number, or one `{{path}}` to a number in the data.
fn amount(fields: &mut Fields<'_>, context: &Context<'_>) -> Result<Amount, Problem> {
    match fields.need("value")? {
        Value::Number(_) => {
            let number = fields.number("value", -AMOUNT_MAX, AMOUNT_MAX)?;
            Ok(Amount::Fixed(number.unwrap_or(0.0)))
        }
        Value::String(text) => path(fields, "value", text, context).map(Amount::Path),
        _ => Err(fields.fail("value", Reason::OnePlaceholder)),
    }
}

fn scale(fields: &mut Fields<'_>) -> Result<f64, Problem> {
    Ok(fields
        .number("max", SCALE_MIN, AMOUNT_MAX)?
        .unwrap_or(DEFAULT_MAX))
}

/// Reads a text that must be exactly one `{{path}}` into the data.
fn path(
    fields: &Fields<'_>,
    key: &str,
    text: &str,
    context: &Context<'_>,
) -> Result<String, Problem> {
    let path = single_path(text, context.params)
        .map_err(|error| fields.fail(key, Reason::Template(error)))?
        .ok_or_else(|| fields.fail(key, Reason::OnePlaceholder))?;
    if context.source.is_none() {
        return Err(fields.fail(key, Reason::NeedsSource));
    }
    Ok(path)
}

fn list(fields: &mut Fields<'_>, context: &Context<'_>, walk: &mut Walk) -> Result<List, Problem> {
    let rows = fields.list("items", LIST_ITEMS_MAX)?;
    let rows = required(fields, "items", rows)?;
    let mut items = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let mut inner = Fields::open(row, &format!("{}[{index}]", fields.at("items")))?;
        let label = context.template(&mut inner, "label", LABEL_MAX_CHARS)?;
        items.push(ListItem {
            label: required(&inner, "label", label)?,
            value: context.template(&mut inner, "value", LABEL_MAX_CHARS)?,
            check: check(&mut inner, context, walk)?,
        });
        inner.close()?;
    }
    Ok(List { items })
}

/// Reads the name of a tick. It needs the checklist source, which is what
/// keeps the ticks, and may be used once in a widget.
fn check(
    fields: &mut Fields<'_>,
    context: &Context<'_>,
    walk: &mut Walk,
) -> Result<Option<String>, Problem> {
    let Some(name) = fields.text("check", NAME_MAX_CHARS)? else {
        return Ok(None);
    };
    let reason = if !is_name(name) {
        Reason::BadName
    } else if !context.is_checklist() {
        Reason::NeedsChecklist
    } else if walk.checks.iter().any(|seen| seen == name) {
        Reason::Duplicate
    } else {
        walk.checks.push(name.to_owned());
        return Ok(Some(name.to_owned()));
    };
    Err(fields.fail("check", reason))
}

fn chart(fields: &mut Fields<'_>, context: &Context<'_>) -> Result<Chart, Problem> {
    let values = match fields.need("values")? {
        Value::Array(_) => Series::Fixed(points(fields)?),
        Value::String(text) => Series::Path(path(fields, "values", text, context)?),
        _ => return Err(fields.fail("values", Reason::OnePlaceholder)),
    };
    let min = fields.number("min", -AMOUNT_MAX, AMOUNT_MAX)?;
    let max = fields.number("max", -AMOUNT_MAX, AMOUNT_MAX)?;
    if min.zip(max).is_some_and(|(min, max)| min >= max) {
        return Err(fields.fail("min", Reason::MinMax));
    }
    Ok(Chart {
        values,
        kind: fields.choice("kind", &CHARTS)?.unwrap_or(ChartKind::Line),
        min,
        max,
    })
}

fn points(fields: &mut Fields<'_>) -> Result<Vec<f64>, Problem> {
    let items = fields.list("values", CHART_POINTS_MAX)?.unwrap_or_default();
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let fail = |reason| fields.fail(&format!("values[{index}]"), reason);
            let number = item.as_number().ok_or_else(|| fail(Reason::NeedsNumber))?;
            number
                .as_f64()
                .filter(|number| number.abs() <= AMOUNT_MAX)
                .ok_or_else(|| fail(Reason::Range(-AMOUNT_MAX, AMOUNT_MAX)))
        })
        .collect()
}

fn button(fields: &mut Fields<'_>, context: &Context<'_>) -> Result<Button, Problem> {
    let label = context.template(fields, "label", LABEL_MAX_CHARS)?;
    let label = required(fields, "label", label)?;
    let opens = fields.get("open").is_some();
    let reports = fields.get("action").is_some();
    let action = match (opens, reports) {
        (true, false) => {
            ButtonAction::Open(source::url(fields, "open", context.params, Purpose::Link)?)
        }
        (false, true) => {
            let name = fields.text("action", NAME_MAX_CHARS)?.unwrap_or_default();
            if !is_name(name) {
                return Err(fields.fail("action", Reason::BadName));
            }
            ButtonAction::Report(name.to_owned())
        }
        _ => return Err(Problem::new(fields.path(), Reason::OpenOrAction)),
    };
    Ok(Button { label, action })
}
