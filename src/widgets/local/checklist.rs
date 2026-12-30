//! A checklist: the ticks of a widget, kept in the widget's own state
//! file.
//!
//! The widget file says which things can be ticked; the state file only
//! says which of them are. So replacing the widget never loses the ticks
//! of items that are still there, and a state file can never add an item.

use std::collections::BTreeSet;

use crate::json::{self, Limits, Number, Object, Value};
use crate::storage::{DataDir, StorageError};
use crate::theme::widgets::STATE_MAX_BYTES;
use crate::widgets::FOLDER;
use crate::widgets::model::{Element, Source, Widget, WidgetId, is_name};

const STATE_VERSION: u64 = 1;
/// A state file is one object with one list of names in it.
const STATE_MAX_DEPTH: usize = 3;

/// The names that are ticked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ticks(BTreeSet<String>);

impl Ticks {
    pub fn is_ticked(&self, name: &str) -> bool {
        self.0.contains(name)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Ticks as a test or a sample wants them, without a file.
    #[cfg(any(test, feature = "dev"))]
    pub(crate) fn of(names: &[&str]) -> Self {
        Self(names.iter().map(|name| (*name).to_owned()).collect())
    }
}

/// The file the ticks of this widget are kept in, relative to the data
/// folder. An id is a plain name, so this cannot leave the widgets folder.
pub fn state_file(id: &WidgetId) -> String {
    format!("{FOLDER}/{}.state.json", id.as_str())
}

/// Everything that can be ticked in this widget, in the order it is shown.
/// Empty for a widget that is not a checklist.
pub fn names(widget: &Widget) -> Vec<&str> {
    let mut names = Vec::new();
    if matches!(widget.source, Some(Source::Checklist)) {
        collect(&widget.elements, &mut names);
    }
    names
}

fn collect<'a>(elements: &'a [Element], names: &mut Vec<&'a str>) {
    for element in elements {
        match element {
            Element::List(list) => {
                names.extend(list.items.iter().filter_map(|item| item.check.as_deref()));
            }
            Element::Row(row) => collect(&row.items, names),
            _ => {}
        }
    }
}

/// The ticks of this widget. A state file that is missing gives none; one
/// that is damaged gives none either and is kept aside. Ticks for items
/// the widget no longer has are left out.
pub fn load(dir: &DataDir, widget: &Widget) -> Ticks {
    let known = names(widget);
    let mut ticks = dir.load(&state_file(&widget.id), parse).value;
    ticks.0.retain(|name| known.contains(&name.as_str()));
    ticks
}

/// Ticks `name`, or clears it when it is ticked, and saves the result in
/// one step. A name the widget does not have changes nothing: the widget
/// may have been replaced since it was drawn.
pub fn toggle(dir: &DataDir, widget: &Widget, name: &str) -> Result<Ticks, StorageError> {
    let mut ticks = load(dir, widget);
    if !names(widget).contains(&name) {
        return Ok(ticks);
    }
    if !ticks.0.remove(name) {
        ticks.0.insert(name.to_owned());
    }
    dir.write(&state_file(&widget.id), to_text(&ticks).as_bytes())?;
    Ok(ticks)
}

/// The data a checklist widget sees: `done`, `left`, `total` and
/// `percent`, and under `ticked` every name with whether it is ticked.
pub fn data(widget: &Widget, ticks: &Ticks) -> Value {
    let names = names(widget);
    let total = names.len();
    let done = names.iter().filter(|name| ticks.is_ticked(name)).count();
    let mut ticked = Object::new();
    for name in &names {
        ticked.insert(*name, ticks.is_ticked(name));
    }
    let mut root = Object::new();
    root.insert("done", done as u64);
    root.insert("left", (total - done) as u64);
    root.insert("total", total as u64);
    if total > 0
        && let Some(percent) = Number::from_f64(done as f64 / total as f64 * 100.0)
    {
        root.insert("percent", percent);
    }
    root.insert("ticked", ticked);
    Value::Object(root)
}

fn to_text(ticks: &Ticks) -> String {
    let mut root = Object::new();
    root.insert("version", STATE_VERSION);
    let names: Vec<Value> = ticks
        .0
        .iter()
        .map(|name| Value::from(name.as_str()))
        .collect();
    root.insert("ticked", names);
    json::to_pretty(&Value::Object(root))
}

/// Reads a state file. Anything that is not exactly what [`to_text`]
/// writes counts as damaged.
fn parse(bytes: &[u8]) -> Option<Ticks> {
    if bytes.len() > STATE_MAX_BYTES {
        return None;
    }
    let limits = Limits {
        max_bytes: STATE_MAX_BYTES,
        max_depth: STATE_MAX_DEPTH,
    };
    let text = std::str::from_utf8(bytes).ok()?;
    let value = json::parse_with(text, limits).ok()?;
    let object = value.as_object()?;
    if object.get("version")?.as_u64()? != STATE_VERSION {
        return None;
    }
    let mut ticks = BTreeSet::new();
    for item in object.get("ticked")?.as_array()? {
        let name = item.as_str().filter(|name| is_name(name))?;
        ticks.insert(name.to_owned());
    }
    Some(Ticks(ticks))
}

#[cfg(test)]
mod tests;
