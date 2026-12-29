//! The settings file in the data folder.

use super::Document;
use crate::storage::{DataDir, Loaded, Note, StorageError};
use crate::strings::{Lang, Text};

/// The name of the settings file in the data folder.
pub const FILE_NAME: &str = "settings.json";

/// Reads the settings. This cannot fail: without a file the defaults come
/// back, and so they do for a file that cannot be read or is damaged, then
/// with a note to show the user. A damaged file is copied aside first and
/// stays where it is until the next [`save`] replaces it.
pub fn load(dir: &DataDir) -> Loaded<Document> {
    dir.load(FILE_NAME, Document::parse)
}

/// Writes the settings, replacing the file in one step.
pub fn save(dir: &DataDir, document: &Document) -> Result<(), StorageError> {
    dir.write(FILE_NAME, document.to_text().as_bytes())
}

/// What to tell the user about a settings file that was not used.
pub fn note_sentence(note: &Note, lang: Lang) -> String {
    match note {
        Note::Damaged {
            kept_as: Some(copy),
        } => format!("{}: {copy}", Text::SettingsDamagedKept.get(lang)),
        Note::Damaged { kept_as: None } => Text::SettingsDamaged.get(lang).to_owned(),
        Note::Unreadable(_) => Text::SettingsUnreadable.get(lang).to_owned(),
    }
}

/// What to tell the user when [`save`] failed.
pub fn save_failed_sentence(lang: Lang) -> &'static str {
    Text::SettingsNotSaved.get(lang)
}

#[cfg(test)]
mod tests;
