//! Writing what a record lists into the registry, and taking it out
//! again. These two are the only places that change anything.

use super::entries::Entry;
use super::record::Record;
use super::{Classes, Contents, MenuError};

/// Whether the key holds this text under this name. The registry does not
/// tell upper from lower case in a name.
fn holds(contents: &Contents, name: &str, text: &str) -> bool {
    contents
        .values
        .iter()
        .any(|(held, value)| held.eq_ignore_ascii_case(name) && value.as_deref() == Some(text))
}

/// Whether the key holds every value of `entry` as it would be written.
pub(super) fn holds_all(contents: &Contents, entry: &Entry) -> bool {
    entry
        .values
        .iter()
        .all(|(name, text)| holds(contents, name, text))
}

/// Whether the key holds exactly what `entry` would write and nothing
/// more: no other value, and no key below it that `planned` does not name.
pub(super) fn holds_only(contents: &Contents, entry: &Entry, planned: &[Entry]) -> bool {
    let is_planned = |name: &String| {
        let below = format!(r"{}\{name}", entry.key);
        planned
            .iter()
            .any(|other| other.key.eq_ignore_ascii_case(&below))
    };
    holds_all(contents, entry)
        && contents.values.len() == entry.values.len()
        && contents.subkeys.iter().all(is_planned)
}

/// Writes what `record` lists. `ours` names the keys that may be there
/// already; any other key that turns out to exist belongs to someone else
/// and stops the writing. `done` gets what was written, also on failure.
pub(super) fn write(
    classes: &mut dyn Classes,
    record: &Record,
    ours: &[String],
    done: &mut Record,
) -> Result<(), MenuError> {
    for parent in &record.parents {
        let made = classes.create(parent).map_err(MenuError::Registry)?;
        if made || ours.contains(parent) {
            done.parents.push(parent.clone());
        }
    }
    for entry in &record.entries {
        let made = classes.create(&entry.key).map_err(MenuError::Registry)?;
        if !made && !ours.contains(&entry.key) {
            return Err(MenuError::NameTaken);
        }
        let mut written = Entry {
            key: entry.key.clone(),
            values: Vec::new(),
        };
        let mut result = Ok(());
        for (name, text) in &entry.values {
            // Listed before it is written: should the write fail half
            // way, this value is looked at when the rest is taken out.
            written.values.push((name.clone(), text.clone()));
            result = classes.write(&entry.key, name, text);
            if result.is_err() {
                break;
            }
        }
        done.entries.push(written);
        result.map_err(MenuError::Registry)?;
    }
    Ok(())
}

/// Takes out what `record` lists: each value that still holds the text
/// that was written, then each key that holds nothing any more, the
/// deepest first. A value that was changed since, and anything another
/// program added, stays where it is, with the key around it.
pub(super) fn undo(classes: &mut dyn Classes, record: &Record) -> Result<(), u32> {
    for entry in record.entries.iter().rev() {
        let Some(contents) = classes.look(&entry.key)? else {
            continue;
        };
        let mut others = 0;
        for (name, value) in &contents.values {
            let as_written = entry.values.iter().any(|(written, text)| {
                name.eq_ignore_ascii_case(written) && value.as_deref() == Some(text.as_str())
            });
            if as_written {
                classes.remove_value(&entry.key, name)?;
            } else {
                others += 1;
            }
        }
        if others == 0 && contents.subkeys.is_empty() {
            classes.remove_empty(&entry.key)?;
        }
    }
    for parent in record.parents.iter().rev() {
        let empty = classes
            .look(parent)?
            .is_some_and(|contents| contents.values.is_empty() && contents.subkeys.is_empty());
        if empty {
            classes.remove_empty(parent)?;
        }
    }
    Ok(())
}
