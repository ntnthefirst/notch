//! Notch in the menu that Explorer shows on a file.
//!
//! Three entries: keep the file in Notch, convert it, send it to a phone.
//! Each starts this program with the file, and [`crate::handover`] takes it
//! from there.
//!
//! The entries are registered the classic way: a key for each under
//! `Software\Classes\*\shell` of the signed-in user, holding the command
//! to run. That shows them on Windows 10, and on Windows 11 under "Show
//! more options". The first level of the Windows 11 menu only takes
//! entries from a packaged app with an identity. This app is not one, so
//! its entries cannot appear there.
//!
//! With several files selected Explorer runs the command once for each
//! file, which Windows offers for up to a hundred files at a time. The
//! panel puts them together again.
//!
//! The menu of Explorer is a setting of Windows, not of the app, so it
//! changes only when the user flips the switch: [`ExplorerMenu::enable`]
//! and [`ExplorerMenu::disable`] are the only functions that write, and
//! nothing calls them on its own account. Before anything is written, what
//! is about to be written is recorded in the data folder. Switching off
//! removes what the record lists, where it still is as it was written, and
//! nothing else. A key under one of the app's names that the record does
//! not list belongs to another program and is left alone.
//!
//! The registry itself sits behind [`Classes`]. A test profile gets the
//! fake, which lives in memory, so no test can change the menu.

mod changes;
mod command;
mod entries;
#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod record;
mod system;

use std::path::Path;

use crate::shelf::targets::Target;
use crate::storage::DataDir;
use crate::strings::{Lang, Text};
use entries::Entry;
use record::Record;

pub use entries::verb;
pub use system::SystemClasses;

/// What a key holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contents {
    /// Every value by its name, the unnamed one under an empty name, with
    /// its text when text is what it holds.
    pub values: Vec<(String, Option<String>)>,
    /// The names of the keys directly below.
    pub subkeys: Vec<String>,
}

/// The classes of the signed-in user in the registry, where Explorer
/// reads its menu from. Keys are named by their path below
/// `Software\Classes`. An error holds the Windows error code.
pub trait Classes {
    /// What `key` holds, or nothing when there is no such key.
    fn look(&self, key: &str) -> Result<Option<Contents>, u32>;
    /// Makes `key` below its parent, which has to exist. Says whether the
    /// key is new: `false` when it was there already.
    fn create(&mut self, key: &str) -> Result<bool, u32>;
    /// Stores text in the value `name` of `key`, which has to exist.
    fn write(&mut self, key: &str, name: &str, text: &str) -> Result<(), u32>;
    /// Removes one value. Fine when it is not there.
    fn remove_value(&mut self, key: &str, name: &str) -> Result<(), u32>;
    /// Removes `key` when it holds no value and no key, and refuses when
    /// it does. Fine when it is not there.
    fn remove_empty(&mut self, key: &str) -> Result<(), u32>;
}

/// What the menu says about the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The entries are not in the menu.
    Off,
    /// The entries are there, and start this copy of the app.
    On,
    /// The entries start a copy of the app in another place, most likely
    /// where it was before it was moved. Switching on points them here.
    Moved,
    /// The entries are there, but not as they would be written now: in
    /// another language, incomplete, or changed by hand. Switching on
    /// writes them again.
    Changed,
    /// A key under one of the app's names is in the menu, and the app did
    /// not put it there.
    NameTaken,
}

impl Status {
    /// Whether the switch in the settings shows as on.
    pub const fn is_on(self) -> bool {
        matches!(self, Self::On | Self::Moved | Self::Changed)
    }
}

/// Why the menu could not be read or changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuError {
    /// Windows refused, with this error code.
    Registry(u32),
    /// Another program has a key under one of the app's names, and that
    /// key is not ours to replace.
    NameTaken,
    /// The record of what was added could not be read or written. Nothing
    /// in the menu was changed.
    Record,
    /// The path of the program cannot be written into a command: it is
    /// not text, or holds a percent sign.
    Place,
}

impl MenuError {
    /// A short sentence for the user.
    pub fn sentence(&self, lang: Lang) -> String {
        match self {
            Self::Registry(code) => {
                format!("{} ({code})", Text::ExplorerMenuFailed.get(lang))
            }
            Self::NameTaken => Text::ExplorerMenuNameTaken.get(lang).to_owned(),
            Self::Record => Text::ExplorerMenuNoRecord.get(lang).to_owned(),
            Self::Place => Text::ExplorerMenuBadPlace.get(lang).to_owned(),
        }
    }
}

/// The app's own entries in the menu.
pub struct ExplorerMenu {
    classes: Box<dyn Classes>,
    data: DataDir,
    /// The path of this program, when it is text.
    program: Option<String>,
}

impl ExplorerMenu {
    /// `exe` is the program the entries have to start: this one. The
    /// record of what was added is kept in `data`.
    pub fn new(classes: Box<dyn Classes>, data: DataDir, exe: &Path) -> Self {
        Self {
            classes,
            data,
            program: exe.to_str().map(str::to_owned),
        }
    }

    /// Reads what the menu says now, against the record and against what
    /// would be written in `lang`. Changes nothing.
    pub fn status(&self, lang: Lang) -> Result<Status, MenuError> {
        let Some(record) = self.record()? else {
            for action in Target::ALL {
                if self.look(&entries::verb_key(action))?.is_some() {
                    return Ok(Status::NameTaken);
                }
            }
            return Ok(Status::Off);
        };
        let (mut present, mut intact) = (false, true);
        for entry in &record.entries {
            match self.look(&entry.key)? {
                Some(contents) => {
                    present = true;
                    intact &= changes::holds_all(&contents, entry);
                }
                None => intact = false,
            }
        }
        let program = self.program.as_deref();
        let here = program.is_some_and(|here| command::same_place(here, &record.program));
        let planned = program.and_then(|here| entries::plan(here, lang));
        Ok(match (present, here) {
            (false, _) => Status::Off,
            (true, false) => Status::Moved,
            (true, true) if intact && planned.as_ref() == Some(&record.entries) => Status::On,
            (true, true) => Status::Changed,
        })
    }

    /// Whether the switch in the settings shows as on.
    pub fn is_enabled(&self, lang: Lang) -> Result<bool, MenuError> {
        Ok(self.status(lang)?.is_on())
    }

    /// Puts the entries in the menu, with their text in `lang`, or writes
    /// them again when they are there but stale. Call this only because
    /// the user flipped the switch.
    ///
    /// When writing fails half way, what was written is removed again.
    pub fn enable(&mut self, lang: Lang) -> Result<(), MenuError> {
        let program = self.program.clone().ok_or(MenuError::Place)?;
        let planned = entries::plan(&program, lang).ok_or(MenuError::Place)?;
        let old = self.record()?;
        let mut ours = self.claim(&planned, old.as_ref())?;
        if let Some(old) = &old {
            changes::undo(self.classes.as_mut(), old).map_err(MenuError::Registry)?;
        }

        let mut parents = Vec::new();
        for parent in entries::PARENTS {
            // A parent is ours when it is missing now, or when it was
            // made the last time and is still there.
            let kept = old.as_ref().is_some_and(|old| old.made(parent));
            if self.look(parent)?.is_none() {
                parents.push(parent.to_owned());
            } else if kept {
                parents.push(parent.to_owned());
                ours.push(parent.to_owned());
            }
        }
        let record = Record {
            program,
            parents,
            entries: planned,
        };
        // Before the first write, so that whatever happens next there is
        // a list of what may have to be removed.
        record::save(&self.data, &record).map_err(|_| MenuError::Record)?;
        self.write(&record, &ours)
    }

    /// The keys of `planned` that are in the registry already and are the
    /// app's own. Fails when one of them belongs to another program.
    fn claim(&self, planned: &[Entry], old: Option<&Record>) -> Result<Vec<String>, MenuError> {
        let mut ours = Vec::new();
        for entry in planned {
            if old.is_some_and(|old| old.lists(&entry.key)) {
                ours.push(entry.key.clone());
            } else if let Some(contents) = self.look(&entry.key)? {
                // Not in the record: only a key that holds exactly what
                // is about to be written counts as the app's own.
                if !changes::holds_only(&contents, entry, planned) {
                    return Err(MenuError::NameTaken);
                }
                ours.push(entry.key.clone());
            }
        }
        Ok(ours)
    }

    /// Takes the entries out of the menu: exactly what the record lists,
    /// where it still is as it was written. Call this only because the
    /// user flipped the switch.
    pub fn disable(&mut self) -> Result<(), MenuError> {
        let Some(record) = self.record()? else {
            // Nothing was added, so there is nothing of ours to remove.
            return Ok(());
        };
        changes::undo(self.classes.as_mut(), &record).map_err(MenuError::Registry)?;
        record::forget(&self.data).map_err(|_| MenuError::Record)
    }

    /// Writes the entries in `lang` when they stand in the menu exactly as
    /// this program wrote them in another language. Anything else, such as
    /// entries of another copy or changed by hand, is left as it is.
    pub fn translate(&mut self, lang: Lang) -> Result<(), MenuError> {
        if self.status(lang)? != Status::Changed {
            return Ok(());
        }
        for other in Lang::ALL.into_iter().filter(|other| *other != lang) {
            if self.status(other)? == Status::On {
                return self.enable(lang);
            }
        }
        Ok(())
    }

    /// Puts the entries in the menu or takes them out. Call this only
    /// because the user flipped the switch.
    pub fn switch(&mut self, on: bool, lang: Lang) -> Result<(), MenuError> {
        if on {
            self.enable(lang)
        } else {
            self.disable()
        }
    }

    fn record(&self) -> Result<Option<Record>, MenuError> {
        record::load(&self.data).map_err(|_| MenuError::Record)
    }

    fn look(&self, key: &str) -> Result<Option<Contents>, MenuError> {
        self.classes.look(key).map_err(MenuError::Registry)
    }

    /// Writes what `record` lists. `ours` are the keys that may be there
    /// already. On failure everything that was written is removed again.
    fn write(&mut self, record: &Record, ours: &[String]) -> Result<(), MenuError> {
        let mut done = Record {
            program: record.program.clone(),
            parents: Vec::new(),
            entries: Vec::new(),
        };
        let classes = self.classes.as_mut();
        match changes::write(classes, record, ours, &mut done) {
            // A parent that another program made in the meantime is not
            // ours to remove later: the record says what really happened.
            Ok(()) if done != *record => {
                record::save(&self.data, &done).map_err(|_| MenuError::Record)
            }
            Ok(()) => Ok(()),
            Err(error) => {
                // When even this fails, the record stays, cut down to
                // what was written: switching off removes the rest.
                let _ = match changes::undo(classes, &done) {
                    Ok(()) => record::forget(&self.data),
                    Err(_) => record::save(&self.data, &done),
                };
                Err(error)
            }
        }
    }
}

#[cfg(test)]
mod tests;
