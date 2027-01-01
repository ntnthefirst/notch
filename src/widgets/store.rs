//! Widget files in the `widgets` folder of the data folder.
//!
//! One file per widget, named after its id. Nothing gets in without
//! passing the validator, and nothing is read back without passing it
//! again: a file somebody edited by hand, or dropped in, is checked like
//! any other. A file that does not pass is skipped with a reason and left
//! exactly as it is.
//!
//! An id is a plain name by construction, so no widget can name a file
//! outside the folder.
//!
//! A widget the user takes away moves to `widgets/trash`, as a deleted
//! note does, and stays there. While it does, no tool can make a widget of
//! that id again.

use std::fs;
use std::iter;

use crate::storage::DataDir;
use crate::strings::{Lang, Text};
use crate::theme::widgets::{FILE_MAX_BYTES, FOLDER_ENTRIES_MAX, WIDGETS_MAX};

use super::FOLDER;
use super::local::checklist::state_file;
use super::model::{Widget, WidgetId};
use super::parse::{Problem, widget_text};
use super::template::is_plain;

const EXTENSION: &str = ".json";
/// The folder inside the widgets folder for what was taken away.
const TRASH: &str = "trash";
/// How many files of the same name the trash keeps apart.
const TRASHED_MAX: u32 = 99;
/// The ending of the files that hold a checklist's ticks.
const STATE_ENDING: &str = ".state.json";
/// Longest file name that is repeated in a reason.
const SHOWN_NAME_CHARS: usize = 48;

/// Why a widget could not be saved or removed.
#[derive(Clone, Debug, PartialEq)]
pub enum StoreError {
    /// The widget did not pass the validator.
    Invalid(Problem),
    /// There are [`WIDGETS_MAX`] widgets already.
    Full,
    NotFound,
    NotSaved,
    NotRemoved,
}

impl StoreError {
    pub fn sentence(&self, lang: Lang) -> String {
        let text = match self {
            Self::Invalid(problem) => return problem.sentence(lang),
            Self::Full => Text::WidgetsFull,
            Self::NotFound => Text::WidgetNotFound,
            Self::NotSaved => Text::WidgetNotSaved,
            Self::NotRemoved => Text::WidgetNotRemoved,
        };
        text.get(lang).to_owned()
    }
}

/// What is in the folder: the widgets that can be shown, by id, and the
/// files that cannot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listing {
    pub widgets: Vec<Widget>,
    pub skipped: Vec<Skipped>,
}

/// A file in the folder that is not shown as a widget.
#[derive(Clone, Debug, PartialEq)]
pub struct Skipped {
    /// The name of the file, made fit to show.
    pub file: String,
    pub reason: SkipReason,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SkipReason {
    /// The name without `.json` is not an id.
    BadFileName,
    TooLarge,
    /// Not a plain file, or Windows would not let it be read.
    Unreadable,
    Invalid(Problem),
    /// The id inside is not the name of the file.
    IdMismatch,
    /// More widgets than are shown.
    Full,
}

impl Skipped {
    pub fn sentence(&self, lang: Lang) -> String {
        let reason = match &self.reason {
            SkipReason::Invalid(problem) => problem.sentence(lang),
            SkipReason::BadFileName => Text::WidgetBadFileName.get(lang).to_owned(),
            SkipReason::TooLarge => Text::WidgetTooLarge.get(lang).to_owned(),
            SkipReason::Unreadable => Text::WidgetUnreadable.get(lang).to_owned(),
            SkipReason::IdMismatch => Text::WidgetIdMismatch.get(lang).to_owned(),
            SkipReason::Full => Text::WidgetsFull.get(lang).to_owned(),
        };
        format!("{}: {reason}", self.file)
    }
}

/// The file of this widget, relative to the data folder.
pub fn file_name(id: &WidgetId) -> String {
    format!("{FOLDER}/{}{EXTENSION}", id.as_str())
}

/// Checks `text` and, when it is a valid widget, saves it under its id in
/// one step. A widget with that id is replaced. Nothing is written when
/// the widget is not valid.
pub fn set(dir: &DataDir, text: &str, lang: Lang) -> Result<Widget, StoreError> {
    let widget = widget_text(text, lang).map_err(StoreError::Invalid)?;
    let name = file_name(&widget.id);
    let path = dir.path(&name).map_err(|_| StoreError::NotSaved)?;
    if !path.exists() && widget_files(dir).len() >= WIDGETS_MAX {
        return Err(StoreError::Full);
    }
    dir.write(&name, text.as_bytes())
        .map_err(|_| StoreError::NotSaved)?;
    Ok(widget)
}

/// Removes the widget with this id, and the ticks it kept.
pub fn remove(dir: &DataDir, id: &str) -> Result<(), StoreError> {
    let id = WidgetId::parse(id).ok_or(StoreError::NotFound)?;
    let path = dir
        .path(&file_name(&id))
        .map_err(|_| StoreError::NotFound)?;
    if !fs::symlink_metadata(&path).is_ok_and(|file| file.is_file()) {
        return Err(StoreError::NotFound);
    }
    fs::remove_file(&path).map_err(|_| StoreError::NotRemoved)?;
    if let Ok(state) = dir.path(&state_file(&id)) {
        // The ticks are ours and mean nothing without the widget. When
        // they cannot be removed the widget is gone all the same.
        let _ = fs::remove_file(state);
    }
    Ok(())
}

/// Moves a file the user no longer wants as a widget to the trash. It is
/// named as it is shown: a file that is no widget may have any name. A
/// file that is gone already is no failure.
pub fn discard(dir: &DataDir, shown: &str) -> Result<(), StoreError> {
    let named = |name: &String| name == shown || shown_name(name) == shown;
    let Some(name) = widget_files(dir).into_iter().find(named) else {
        return Ok(());
    };
    let stem = name.strip_suffix(EXTENSION).unwrap_or(&name);
    let from = format!("{FOLDER}/{name}");
    let numbered = (2..=TRASHED_MAX).map(|n| format!("{stem}.{n}{EXTENSION}"));
    let moved = iter::once(name.clone()).chain(numbered).any(|to| {
        let to = format!("{FOLDER}/{TRASH}/{to}");
        dir.move_new(&from, &to).unwrap_or(false)
    });
    moved.then_some(()).ok_or(StoreError::NotRemoved)
}

/// Whether the user took a widget of this id away.
pub fn is_discarded(dir: &DataDir, id: &WidgetId) -> bool {
    dir.path(&format!("{FOLDER}/{TRASH}/{}{EXTENSION}", id.as_str()))
        .is_ok_and(|path| fs::symlink_metadata(path).is_ok())
}

/// Reads every widget in the folder, in the order of their ids. Files that
/// are not valid widgets are skipped, with the reason.
pub fn list(dir: &DataDir, lang: Lang) -> Listing {
    let mut listing = Listing::default();
    for name in widget_files(dir) {
        match load(dir, &name, lang) {
            Ok(_) if listing.widgets.len() >= WIDGETS_MAX => {
                listing.skipped.push(skipped(&name, SkipReason::Full));
            }
            Ok(widget) => listing.widgets.push(widget),
            Err(reason) => listing.skipped.push(skipped(&name, reason)),
        }
    }
    listing
}

/// Whether the folder holds a file that is meant as a widget. Reads no
/// file, so it may be asked each time the panel opens.
pub fn any(dir: &DataDir) -> bool {
    !widget_files(dir).is_empty()
}

/// The names of the files in the folder that claim to be widgets, sorted.
/// State files, copies of damaged files and anything else that is not
/// `<name>.json` are not widgets and are passed over without a word.
fn widget_files(dir: &DataDir) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir.root().join(FOLDER)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .take(FOLDER_ENTRIES_MAX)
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.ends_with(EXTENSION) && !name.ends_with(STATE_ENDING))
        .collect();
    names.sort();
    names
}

fn load(dir: &DataDir, name: &str, lang: Lang) -> Result<Widget, SkipReason> {
    let stem = name.strip_suffix(EXTENSION).unwrap_or(name);
    let id = WidgetId::parse(stem).ok_or(SkipReason::BadFileName)?;
    let relative = file_name(&id);
    let path = dir.path(&relative).map_err(|_| SkipReason::BadFileName)?;
    // A link is not followed: it could point at any file on the computer.
    let file = fs::symlink_metadata(&path).map_err(|_| SkipReason::Unreadable)?;
    if !file.is_file() {
        return Err(SkipReason::Unreadable);
    }
    if file.len() > FILE_MAX_BYTES as u64 {
        return Err(SkipReason::TooLarge);
    }
    let bytes = dir
        .read(&relative)
        .ok()
        .flatten()
        .ok_or(SkipReason::Unreadable)?;
    if bytes.len() > FILE_MAX_BYTES {
        return Err(SkipReason::TooLarge);
    }
    let text = String::from_utf8(bytes).map_err(|_| SkipReason::Unreadable)?;
    let widget = widget_text(&text, lang).map_err(SkipReason::Invalid)?;
    if widget.id != id {
        return Err(SkipReason::IdMismatch);
    }
    Ok(widget)
}

fn skipped(name: &str, reason: SkipReason) -> Skipped {
    let file = shown_name(name);
    Skipped { file, reason }
}

/// A file name made fit to show.
fn shown_name(name: &str) -> String {
    name.chars()
        .take(SHOWN_NAME_CHARS)
        .map(|character| if is_plain(character) { character } else { '?' })
        .collect()
}

#[cfg(test)]
mod tests;
