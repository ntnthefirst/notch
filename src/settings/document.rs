//! The settings file as a whole.

use super::migrate::{self, Step};
use super::{Change, Settings, diff};
use crate::json::{self, Object, Value};

/// The settings together with everything else the settings file held.
///
/// A file may hold keys this version does not know: sections of a newer
/// version, or notes someone added by hand. They are kept exactly as they
/// were and written back on every save, in their old place.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    /// The file as it will be written: what was read, brought up to date,
    /// with the settings of now in it.
    file: Object,
    settings: Settings,
}

/// What there is before any settings file exists: the defaults.
impl Default for Document {
    fn default() -> Self {
        Self::from_file(Object::new(), migrate::STEPS)
    }
}

impl Document {
    /// Reads the bytes of a settings file. Gives nothing when they are not
    /// a JSON object; anything less serious is forgiven field by field.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        match json::parse_bytes(bytes).ok()? {
            Value::Object(file) => Some(Self::from_file(file, migrate::STEPS)),
            _ => None,
        }
    }

    /// Brings a parsed file up to date through `steps` and reads it.
    pub(super) fn from_file(mut file: Object, steps: &[Step]) -> Self {
        migrate::run(&mut file, steps);
        let settings = Settings::read(&file);
        // Spells out every setting, and puts a usable value where the file
        // held one that could not be used.
        settings.write(&mut file);
        Self { file, settings }
    }

    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Replaces the settings and tells which of them changed.
    pub fn set(&mut self, settings: Settings) -> Vec<Change> {
        let changes = diff(&self.settings, &settings);
        settings.write(&mut self.file);
        self.settings = settings;
        changes
    }

    /// The file to write.
    pub fn to_json(&self) -> Value {
        Value::Object(self.file.clone())
    }

    /// The text of the file to write.
    pub fn to_text(&self) -> String {
        let mut text = json::to_pretty(&self.to_json());
        text.push('\n');
        text
    }
}
