//! The list of kept files in the data folder.
//!
//! Only paths are saved, each with the moment it was put on the shelf.
//! Nothing of the files themselves is copied, read or kept. The list is
//! replaced in one step, so a crash leaves the old list or the new one.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use super::model::Shelf;
use crate::json::{self, Object, Value};
use crate::storage::{DataDir, Loaded, Note, StorageError};
use crate::strings::{Lang, Text};

#[cfg(test)]
mod tests;

/// The name of the list in the data folder.
pub const FILE_NAME: &str = "shelf.json";

/// The layout this version writes. A list with a higher number comes from
/// a newer version and is not guessed at.
const VERSION: u64 = 1;

const KEY_VERSION: &str = "version";
const KEY_ITEMS: &str = "items";
const KEY_PATH: &str = "path";
/// A path that is not valid Unicode, as its UTF-16 units. Windows allows
/// such names, and JSON text cannot hold them.
const KEY_WIDE: &str = "wide";
const KEY_ADDED: &str = "added";

/// The list as it was read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    /// Path and moment of keeping, in shelf order. Pass them to
    /// [`Shelf::restore`].
    pub entries: Vec<(PathBuf, u64)>,
    /// Entries that made no sense and were left out.
    pub left_out: usize,
}

/// Reads the list. This cannot fail: without a file the list is empty,
/// and so it is for a file that cannot be read or is damaged, then with a
/// note to show the user. A damaged file is copied aside first. A single
/// entry that makes no sense is left out and the rest still loads.
pub fn load(dir: &DataDir) -> Loaded<Saved> {
    dir.load(FILE_NAME, parse)
}

/// Writes the list, replacing the file in one step.
pub fn save(dir: &DataDir, shelf: &Shelf) -> Result<(), StorageError> {
    dir.write(FILE_NAME, to_text(shelf).as_bytes())
}

/// What to tell the user about a list that was not used.
pub fn note_sentence(note: &Note, lang: Lang) -> &'static str {
    match note {
        Note::Damaged { .. } => Text::ShelfListDamaged.get(lang),
        Note::Unreadable(_) => Text::ShelfListUnreadable.get(lang),
    }
}

/// What to tell the user when [`save`] failed.
pub fn save_failed_sentence(lang: Lang) -> &'static str {
    Text::ShelfListNotSaved.get(lang)
}

fn to_text(shelf: &Shelf) -> String {
    let items = shelf.items().iter().map(|item| {
        let mut entry = Object::new();
        match item.path.to_str() {
            Some(text) => entry.insert(KEY_PATH, text),
            None => entry.insert(KEY_WIDE, wide_units(&item.path)),
        };
        entry.insert(KEY_ADDED, item.added_ms);
        Value::Object(entry)
    });
    let mut file = Object::new();
    file.insert(KEY_VERSION, VERSION);
    file.insert(KEY_ITEMS, Value::Array(items.collect()));
    let mut text = json::to_pretty(&Value::Object(file));
    text.push('\n');
    text
}

fn wide_units(path: &Path) -> Value {
    let units = path.as_os_str().encode_wide();
    Value::Array(units.map(|unit| Value::from(u32::from(unit))).collect())
}

/// Gives nothing when the bytes are not a list this version can read;
/// anything less serious is forgiven entry by entry.
fn parse(bytes: &[u8]) -> Option<Saved> {
    let file = json::parse_bytes(bytes).ok()?;
    let version = file.get(KEY_VERSION)?.as_u64()?;
    if version == 0 || version > VERSION {
        return None;
    }
    let mut saved = Saved::default();
    for item in file.get(KEY_ITEMS)?.as_array()? {
        match entry(item) {
            Some(entry) => saved.entries.push(entry),
            None => saved.left_out += 1,
        }
    }
    Some(saved)
}

fn entry(item: &Value) -> Option<(PathBuf, u64)> {
    let path = match item.get(KEY_PATH) {
        Some(text) => PathBuf::from(text.as_str()?),
        None => {
            let units = item.get(KEY_WIDE)?.as_array()?.iter();
            let units: Option<Vec<u16>> = units
                .map(|unit| unit.as_u64().and_then(|unit| u16::try_from(unit).ok()))
                .collect();
            PathBuf::from(OsString::from_wide(&units?))
        }
    };
    // A path that is not whole would be read from wherever the app
    // happens to run, which is not what was kept.
    if !path.is_absolute() {
        return None;
    }
    // A missing moment only costs the "added" time, not the file.
    let added_ms = item.get(KEY_ADDED).and_then(Value::as_u64).unwrap_or(0);
    Some((path, added_ms))
}
