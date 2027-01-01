//! Widgets from tools: what is behind `set_widget`, `remove_widget` and
//! `list_widgets`.
//!
//! A tool hands in a widget as data. It goes through the same validator
//! and into the same folder as a widget the user wrote, and what the
//! validator says about a bad one goes back to the tool as it is.
//!
//! A tool can only replace or remove what a tool made. Which widgets
//! those are is kept in a small record in the data folder: for each id, a
//! fingerprint of the file as the tool left it. A file that is not in the
//! record, or that was changed by hand since, is the user's. No tool can
//! replace it, remove it or see it listed.

use std::collections::BTreeMap;
use std::fs;

use crate::ai::service::WidgetHost;
use crate::json::{self, Object, Value};
use crate::storage::{DataDir, fingerprint};
use crate::strings::Lang;
use crate::theme::widgets::{FILE_MAX_BYTES, FOLDER_ENTRIES_MAX};

use super::model::WidgetId;
use super::store;

/// The record of what tools made, in the data folder.
const RECORD: &str = "widgets-from-tools.json";
/// The one field of the record: a fingerprint for each id.
const MADE: &str = "made";

/// Said to a tool; tools read English.
pub const ID_MISMATCH: &str = "The id inside the widget is not the id it was given.";
pub const NOT_A_TOOLS: &str =
    "A widget with that id exists and was not made by a tool. Use another id.";
pub const USER_REMOVED: &str =
    "The user removed a widget with that id. Do not bring it back; use another id.";
const LANG: Lang = Lang::En;

/// The widgets in a data folder, as tools may see and change them.
pub struct ToolWidgets {
    dir: DataDir,
    /// The widgets tools made: each id with the fingerprint of its file as
    /// the tool left it.
    made: BTreeMap<String, u64>,
    changed: bool,
}

impl ToolWidgets {
    /// Reads the record of what tools made. Without a record, or with one
    /// that is damaged, no widget counts as a tool's: that way round, no
    /// mistake can cost the user a file.
    pub fn open(dir: DataDir) -> Self {
        let made = dir.load(RECORD, read_record).value;
        Self {
            dir,
            made,
            changed: false,
        }
    }

    /// Whether a tool changed the widgets since this was last asked: the
    /// moment to read the folder again.
    pub const fn take_changed(&mut self) -> bool {
        std::mem::replace(&mut self.changed, false)
    }

    /// Whether the widget `id` is there, was made by a tool, and is still
    /// as the tool left it.
    fn is_a_tools(&self, id: &WidgetId) -> bool {
        self.made
            .get(id.as_str())
            .is_some_and(|left| self.on_disk(id) == Some(*left))
    }

    /// The fingerprint of the file of this widget, when it is a plain file
    /// of a size a widget can have.
    fn on_disk(&self, id: &WidgetId) -> Option<u64> {
        let name = store::file_name(id);
        let path = self.dir.path(&name).ok()?;
        // A link is not followed: it could point at any file.
        let file = fs::symlink_metadata(path).ok()?;
        if !file.is_file() || file.len() > FILE_MAX_BYTES as u64 {
            return None;
        }
        let bytes = self.dir.read(&name).ok()??;
        Some(fingerprint(&bytes))
    }

    /// Whether anything at all has the place of this widget.
    fn is_taken(&self, id: &WidgetId) -> bool {
        self.dir
            .path(&store::file_name(id))
            .is_ok_and(|path| fs::symlink_metadata(path).is_ok())
    }

    /// Writes the record, without the widgets that are gone or that the
    /// user changed since.
    fn save_record(&mut self) {
        let made = std::mem::take(&mut self.made);
        self.made = made
            .into_iter()
            .filter(|(id, left)| {
                WidgetId::parse(id).is_some_and(|id| self.on_disk(&id) == Some(*left))
            })
            .collect();
        let mut ids = Object::new();
        for (id, left) in &self.made {
            ids.insert(id.as_str(), *left);
        }
        let mut record = Object::new();
        record.insert(MADE, ids);
        let text = json::to_pretty(&Value::Object(record));
        // When this fails the record in the file falls behind what is
        // known here. That errs on the safe side: after a restart such a
        // widget counts as the user's.
        let _ = self.dir.write(RECORD, text.as_bytes());
    }
}

impl WidgetHost for ToolWidgets {
    fn set(&mut self, id: &str, widget: &Value) -> Result<(), String> {
        let document = with_id(widget, id)?;
        if WidgetId::parse(id).is_some_and(|id| self.is_taken(&id) && !self.is_a_tools(&id)) {
            return Err(NOT_A_TOOLS.to_owned());
        }
        let gone = |id: &WidgetId| !self.is_taken(id) && store::is_discarded(&self.dir, id);
        if WidgetId::parse(id).is_some_and(|id| gone(&id)) {
            return Err(USER_REMOVED.to_owned());
        }
        // As a person would write it, when that fits in a widget file.
        let mut text = json::to_pretty(&document);
        if text.len() > FILE_MAX_BYTES {
            text = json::to_compact(&document);
        }
        let saved = store::set(&self.dir, &text, LANG).map_err(|error| error.sentence(LANG))?;
        self.made
            .insert(saved.id.as_str().to_owned(), fingerprint(text.as_bytes()));
        self.changed = true;
        self.save_record();
        Ok(())
    }

    fn remove(&mut self, id: &str) -> bool {
        let Some(id) = WidgetId::parse(id) else {
            return false;
        };
        if !self.is_a_tools(&id) || store::remove(&self.dir, id.as_str()).is_err() {
            return false;
        }
        self.changed = true;
        self.save_record();
        true
    }

    fn list(&self) -> Vec<String> {
        self.made
            .keys()
            .filter(|id| WidgetId::parse(id).is_some_and(|id| self.is_a_tools(&id)))
            .cloned()
            .collect()
    }
}

/// The widget as it goes into its file: with its id inside. A tool names
/// the id beside the widget and may leave it out of the widget itself;
/// when it is in both places, the two have to agree.
fn with_id(widget: &Value, id: &str) -> Result<Value, String> {
    let Value::Object(fields) = widget else {
        // The validator says what is wrong with it in its own words.
        return Ok(widget.clone());
    };
    match fields.get("id") {
        Some(inside) if inside.as_str() == Some(id) => Ok(widget.clone()),
        Some(_) => Err(ID_MISMATCH.to_owned()),
        None => {
            let mut whole = Object::new();
            whole.insert("id", id);
            for (key, value) in fields.iter() {
                whole.insert(key, value.clone());
            }
            Ok(Value::Object(whole))
        }
    }
}

/// Reads the record. Anything in it that is not an id with a fingerprint
/// makes the whole record count as damaged.
fn read_record(bytes: &[u8]) -> Option<BTreeMap<String, u64>> {
    let record = json::parse_bytes(bytes).ok()?;
    let Value::Object(ids) = record.get(MADE)? else {
        return None;
    };
    if ids.len() > FOLDER_ENTRIES_MAX {
        return None;
    }
    ids.iter()
        .map(|(id, left)| {
            WidgetId::parse(id)?;
            Some((id.to_owned(), left.as_u64()?))
        })
        .collect()
}

#[cfg(test)]
mod tests;
