//! Starting with Windows.
//!
//! Windows starts every program listed in the `Run` key of the signed-in
//! user when that user signs in. Being on that list is a setting of
//! Windows, not of the app, so it changes only when the user flips the
//! switch: [`Autostart::switch`] is the one function that writes, and
//! nothing calls it on its own account. [`Autostart::status`] only reads.
//!
//! Switching on writes one value, under the app's own name. Switching off
//! removes that value. No other value in the key is read, changed or
//! removed, and a value under the app's name that belongs to another
//! program is left alone as well.
//!
//! The key itself sits behind [`RunKey`]. A test profile gets the fake,
//! which lives in memory, so no test can change what starts with Windows.

mod command;
#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

use std::path::Path;

use crate::strings::{Lang, Text};

pub use system::SystemRunKey;

/// The name under which the app is listed.
pub const VALUE_NAME: &str = "Notch";

/// The list of programs that Windows starts at sign-in: one command per
/// name. An error holds the Windows error code.
pub trait RunKey {
    /// The command listed under `name`, if there is one.
    fn read(&self, name: &str) -> Result<Option<String>, u32>;
    /// Lists `command` under `name`, replacing what was there.
    fn write(&mut self, name: &str, command: &str) -> Result<(), u32>;
    /// Takes `name` off the list. Fine when it is not on it.
    fn remove(&mut self, name: &str) -> Result<(), u32>;
}

/// What the list says about the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Windows does not start the app.
    Off,
    /// Windows starts this copy of the app.
    On,
    /// Windows starts a copy of the app in another place, most likely
    /// where it was before it was moved. Switching on points it here.
    Moved,
    /// Another program is listed under the app's name.
    NameTaken,
}

impl Status {
    /// Whether the switch in the settings shows as on.
    pub const fn is_on(self) -> bool {
        matches!(self, Self::On | Self::Moved)
    }
}

/// Why the list could not be read or changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutostartError {
    /// Windows refused, with this error code.
    Registry(u32),
    /// Another program is listed under the app's name, and that entry is
    /// not ours to replace.
    NameTaken,
}

impl AutostartError {
    /// A short sentence for the user.
    pub fn sentence(&self, lang: Lang) -> String {
        match self {
            Self::Registry(code) => format!("{} ({code})", Text::AutostartFailed.get(lang)),
            Self::NameTaken => Text::AutostartNameTaken.get(lang).to_owned(),
        }
    }
}

/// The app's own place on the list.
pub struct Autostart {
    key: Box<dyn RunKey>,
    /// The command that starts this copy of the app.
    command: String,
}

impl Autostart {
    /// `exe` is the program Windows has to start: this one.
    pub fn new(key: Box<dyn RunKey>, exe: &Path) -> Self {
        Self {
            key,
            command: command::for_program(exe),
        }
    }

    /// Reads what the list says now. Changes nothing.
    pub fn status(&self) -> Result<Status, AutostartError> {
        let listed = self
            .key
            .read(VALUE_NAME)
            .map_err(AutostartError::Registry)?;
        Ok(match listed {
            None => Status::Off,
            Some(listed) if command::same_program(&listed, &self.command) => Status::On,
            Some(listed) if command::same_file_name(&listed, &self.command) => Status::Moved,
            Some(_) => Status::NameTaken,
        })
    }

    /// Puts the app on the list or takes it off. Call this only because
    /// the user flipped the switch.
    pub fn switch(&mut self, on: bool) -> Result<(), AutostartError> {
        let change = match (self.status()?, on) {
            (Status::NameTaken, true) => return Err(AutostartError::NameTaken),
            // Already as asked, or not ours to remove.
            (Status::On, true) | (Status::Off | Status::NameTaken, false) => Ok(()),
            (Status::Off | Status::Moved, true) => self.key.write(VALUE_NAME, &self.command),
            (Status::On | Status::Moved, false) => self.key.remove(VALUE_NAME),
        };
        change.map_err(AutostartError::Registry)
    }
}

#[cfg(test)]
mod tests;
