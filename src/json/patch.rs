//! Reversible additions to a JSON document that belongs to someone else.
//!
//! Linking the app into another program means adding a few entries to that
//! program's settings. [`apply`] adds them and leaves everything else as it
//! was, keys in their order. It returns an [`Undo`] that lists exactly what
//! was added. [`undo`] later removes those entries, and only where they are
//! still what was written: anything the owner changed in the meantime is
//! theirs and stays.
//!
//! The record has to outlive the app, so it converts to and from JSON.

use std::fmt;

use super::value::{Object, Value};

/// One thing to add to a document. `path` names the keys that lead from the
/// top of the document to the object or array that is added to.
#[derive(Clone, Debug, PartialEq)]
pub enum Addition {
    /// A member `key` in the object at `path`.
    Key {
        path: Vec<String>,
        key: String,
        value: Value,
    },
    /// An item at the end of the array at `path`.
    Item { path: Vec<String>, value: Value },
}

impl Addition {
    pub fn key(path: &[&str], key: &str, value: impl Into<Value>) -> Self {
        Self::Key {
            path: owned(path),
            key: key.to_owned(),
            value: value.into(),
        }
    }

    pub fn item(path: &[&str], value: impl Into<Value>) -> Self {
        Self::Item {
            path: owned(path),
            value: value.into(),
        }
    }
}

fn owned(path: &[&str]) -> Vec<String> {
    path.iter().map(|part| (*part).to_owned()).collect()
}

/// Why nothing was added. The document is left exactly as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatchError {
    /// What is at this path is not the object or array that is needed
    /// there, so adding to it would mean replacing it.
    WrongType { path: Vec<String> },
    /// This key already holds a different value.
    Occupied { path: Vec<String> },
}

impl fmt::Display for PatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongType { path } => {
                write!(
                    f,
                    "\"{}\" holds something else than expected",
                    path.join(".")
                )
            }
            Self::Occupied { path } => {
                write!(f, "\"{}\" already has another value", path.join("."))
            }
        }
    }
}

impl std::error::Error for PatchError {}

/// What [`apply`] added, in the order it was added. Objects and arrays that
/// had to be created on the way are listed too, as empty values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Undo {
    added: Vec<Addition>,
}

impl Undo {
    pub fn added(&self) -> &[Addition] {
        &self.added
    }

    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
    }

    /// Appends the record of a later [`apply`] on the same document.
    pub fn merge(&mut self, later: Self) {
        self.added.extend(later.added);
    }
}

/// What [`undo`] did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UndoReport {
    /// How many additions were still as written and are now removed.
    pub removed: usize,
    /// How many additions were already gone.
    pub missing: usize,
    /// Additions that now hold something else and were left alone.
    pub kept: Vec<Addition>,
}

/// Adds everything in `additions`, or nothing when one of them cannot be
/// added. What is already there with the same value is not added again and
/// not recorded: it was not ours to begin with, or an earlier record has it.
/// Applying twice therefore changes nothing the second time.
pub fn apply(document: &mut Value, additions: &[Addition]) -> Result<Undo, PatchError> {
    let mut draft = document.clone();
    let mut added = Vec::new();
    for addition in additions {
        add(&mut draft, addition, &mut added)?;
    }
    *document = draft;
    Ok(Undo { added })
}

fn add(root: &mut Value, addition: &Addition, added: &mut Vec<Addition>) -> Result<(), PatchError> {
    match addition {
        Addition::Key { path, key, value } => {
            let target = container(root, path, Value::Object(Object::new()), added)?;
            let wrong_type = || PatchError::WrongType { path: path.clone() };
            let object = target.as_object_mut().ok_or_else(wrong_type)?;
            match object.get(key) {
                Some(existing) if existing == value => {}
                Some(_) => {
                    let mut occupied = path.clone();
                    occupied.push(key.clone());
                    return Err(PatchError::Occupied { path: occupied });
                }
                None => {
                    object.insert(key.clone(), value.clone());
                    added.push(addition.clone());
                }
            }
        }
        Addition::Item { path, value } => {
            let target = container(root, path, Value::Array(Vec::new()), added)?;
            let wrong_type = || PatchError::WrongType { path: path.clone() };
            let items = target.as_array_mut().ok_or_else(wrong_type)?;
            if !items.contains(value) {
                items.push(value.clone());
                added.push(addition.clone());
            }
        }
    }
    Ok(())
}

/// Walks down `path`, creating what is missing: objects on the way, and
/// `empty` at the end. Whatever is created is recorded as an addition.
fn container<'a>(
    root: &'a mut Value,
    path: &[String],
    empty: Value,
    added: &mut Vec<Addition>,
) -> Result<&'a mut Value, PatchError> {
    let mut current = root;
    for (depth, part) in path.iter().enumerate() {
        let parent = &path[..depth];
        let object = current
            .as_object_mut()
            .ok_or_else(|| PatchError::WrongType {
                path: parent.to_vec(),
            })?;
        let last = depth + 1 == path.len();
        let fresh = || {
            if last {
                empty.clone()
            } else {
                Value::Object(Object::new())
            }
        };
        let (next, created) = object.get_or_insert_with(part, fresh);
        if created {
            added.push(Addition::Key {
                path: parent.to_vec(),
                key: part.clone(),
                value: next.clone(),
            });
        }
        current = next;
    }
    Ok(current)
}

/// Removes what `record` lists, newest first, wherever it is still what was
/// written. An object or array that was created for an addition goes too,
/// but only once it is empty again.
pub fn undo(document: &mut Value, record: &Undo) -> UndoReport {
    let mut report = UndoReport::default();
    for addition in record.added.iter().rev() {
        match remove(document, addition) {
            Removal::Removed => report.removed += 1,
            Removal::Missing => report.missing += 1,
            Removal::Changed => report.kept.push(addition.clone()),
        }
    }
    report
}

enum Removal {
    Removed,
    Missing,
    Changed,
}

fn remove(root: &mut Value, addition: &Addition) -> Removal {
    match addition {
        Addition::Key { path, key, value } => {
            let Some(object) = find(root, path).and_then(Value::as_object_mut) else {
                return Removal::Missing;
            };
            match object.get(key) {
                Some(current) if current == value => {
                    object.remove(key);
                    Removal::Removed
                }
                Some(_) => Removal::Changed,
                None => Removal::Missing,
            }
        }
        Addition::Item { path, value } => {
            let Some(items) = find(root, path).and_then(Value::as_array_mut) else {
                return Removal::Missing;
            };
            // Ours went in at the end, so of equal items the last is ours.
            match items.iter().rposition(|item| item == value) {
                Some(index) => {
                    items.remove(index);
                    Removal::Removed
                }
                None => Removal::Missing,
            }
        }
    }
}

fn find<'a>(root: &'a mut Value, path: &[String]) -> Option<&'a mut Value> {
    path.iter().try_fold(root, |value, part| {
        value
            .as_object_mut()
            .and_then(|object| object.get_mut(part))
    })
}

const ADDED: &str = "added";
const PATH: &str = "path";
const KEY: &str = "key";
const VALUE: &str = "value";
const ITEM: &str = "item";

impl Undo {
    /// The record as JSON, to keep until the link is undone.
    pub fn to_json(&self) -> Value {
        let entries = self.added.iter().map(entry_to_json).collect::<Vec<_>>();
        let mut record = Object::new();
        record.insert(ADDED, entries);
        Value::Object(record)
    }

    /// Reads a record written by [`Undo::to_json`]. Anything that is not
    /// exactly such a record gives nothing: an undo must never guess.
    pub fn from_json(value: &Value) -> Option<Self> {
        let record = value.as_object()?;
        let entries = record.get(ADDED)?.as_array()?;
        if record.len() != 1 {
            return None;
        }
        let added = entries.iter().map(entry_from_json).collect::<Option<_>>()?;
        Some(Self { added })
    }
}

fn entry_to_json(addition: &Addition) -> Value {
    let mut entry = Object::new();
    let path_of = |path: &[String]| path.iter().cloned().map(Value::from).collect::<Vec<_>>();
    match addition {
        Addition::Key { path, key, value } => {
            entry.insert(PATH, path_of(path));
            entry.insert(KEY, key.as_str());
            entry.insert(VALUE, value.clone());
        }
        Addition::Item { path, value } => {
            entry.insert(PATH, path_of(path));
            entry.insert(ITEM, value.clone());
        }
    }
    Value::Object(entry)
}

fn entry_from_json(value: &Value) -> Option<Addition> {
    let entry = value.as_object()?;
    let path = entry
        .get(PATH)?
        .as_array()?
        .iter()
        .map(|part| part.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()?;
    match (
        entry.get(KEY),
        entry.get(VALUE),
        entry.get(ITEM),
        entry.len(),
    ) {
        (Some(key), Some(value), None, 3) => Some(Addition::Key {
            path,
            key: key.as_str()?.to_owned(),
            value: value.clone(),
        }),
        (None, None, Some(item), 2) => Some(Addition::Item {
            path,
            value: item.clone(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod tests;
