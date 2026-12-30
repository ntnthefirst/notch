//! Carries out what the window asks, against ports: the settings file,
//! the run key, the Explorer menu, the settings of the AI tools, the
//! shortcuts and the calendars. A port that fails leaves the setting as it
//! was, so the switch falls back, and gives one sentence to show.

mod book;

use std::path::{Path, PathBuf};

pub use book::Book;

use super::effect::SettingsEffect;
use super::model::{LangChoice, Model, ToolState};
use crate::ai::{Tool, link};
use crate::autostart::Autostart;
use crate::explorer_menu::ExplorerMenu;
use crate::hotkeys::{Action, Binding, Bindings, State};
use crate::pages::Copied;
use crate::settings::shortcut::Shortcut;
use crate::settings::shortcuts::Shortcuts;
use crate::settings::store;
use crate::settings::{Change, Document, Settings};
use crate::smart::counters::AppUsage;
use crate::storage::DataDir;
use crate::strings::{Lang, Text};

/// Registers the global shortcuts and says how each one stands.
pub trait Keys {
    fn apply(&mut self, shortcuts: &Shortcuts) -> Vec<Binding>;
}

impl Keys for Bindings {
    fn apply(&mut self, shortcuts: &Shortcuts) -> Vec<Binding> {
        Bindings::apply(self, shortcuts)
    }
}

/// What the window's requests are carried out with. The app hands in the
/// real ones, tests their fakes.
pub struct Ports {
    pub data: DataDir,
    pub autostart: Autostart,
    pub menu: ExplorerMenu,
    /// Where the AI tools keep their settings.
    pub roots: link::Roots,
    /// The program that is linked to the AI tools: this one.
    pub exe: PathBuf,
    pub keys: Box<dyn Keys>,
    /// Seconds since 1970, for the names of backups.
    pub clock: fn() -> u64,
}

/// What is left for the app to do after a request.
#[derive(Debug, PartialEq)]
pub enum Handed {
    /// The settings were stored; these differ from before.
    Changed(Vec<Change>),
    ClearClipboard,
    ResetHabits,
    Copy(Copied),
    Paste,
    Close,
}

#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    /// Why something did not happen, or what to know about what did.
    pub sentence: Option<String>,
    /// A calendar was added: the window empties its fields.
    pub added: bool,
    pub handed: Option<Handed>,
}

impl Outcome {
    fn said(sentence: impl Into<String>) -> Self {
        Self {
            sentence: Some(sentence.into()),
            ..Self::default()
        }
    }

    fn handed(handed: Handed) -> Self {
        Self {
            handed: Some(handed),
            ..Self::default()
        }
    }
}

pub struct Backend {
    ports: Ports,
    document: Document,
    windows_lang: Lang,
    bindings: Vec<Binding>,
}

impl Backend {
    /// `bindings` is how the shortcuts stand now.
    pub fn new(ports: Ports, document: Document, windows: Lang, bindings: Vec<Binding>) -> Self {
        Self {
            ports,
            document,
            windows_lang: windows,
            bindings,
        }
    }

    pub fn settings(&self) -> &Settings {
        self.document.settings()
    }

    fn lang(&self) -> Lang {
        self.settings().general.language.resolve(self.windows_lang)
    }

    /// What the window is drawn from. `habits` is what the local counters
    /// learned.
    pub fn model(&self, book: &dyn Book, habits: Vec<AppUsage>) -> Model {
        let lang = self.lang();
        let problem = |action: Action| {
            let binding = self.bindings.iter().find(|b| b.action == action)?;
            binding.problem(lang).or_else(|| binding.warning(lang))
        };
        let status = self.ports.autostart.status();
        Model {
            settings: self.settings().clone(),
            windows_lang: LangChoice(self.windows_lang),
            starts_with_windows: status.is_ok_and(|status| status.is_on()),
            in_explorer_menu: self.ports.menu.is_enabled(lang).unwrap_or(false),
            shortcut_problems: Action::ALL.map(problem),
            calendars: book.entries(),
            tools: Tool::ALL.into_iter().map(|tool| self.tool(tool)).collect(),
            habits,
            data_folder: self.ports.data.root().display().to_string(),
        }
    }

    fn tool(&self, tool: Tool) -> ToolState {
        let places = link::places(tool, &self.ports.roots);
        let home = self.ports.roots.home.as_deref();
        let files = places.iter().flat_map(|places| {
            let hooks = places.hooks.as_deref();
            std::iter::once(places.servers.as_path()).chain(hooks)
        });
        ToolState {
            tool,
            installed: places.as_ref().is_some_and(link::Places::installed),
            linked: link::is_linked(tool, &self.ports.data),
            files: files.map(|file| short(file, home)).collect(),
        }
    }

    pub fn carry(&mut self, effect: SettingsEffect, book: &mut dyn Book) -> Outcome {
        let lang = self.lang();
        match effect {
            SettingsEffect::Change(settings) => self.change(*settings),
            SettingsEffect::StartWithWindows(on) => match self.ports.autostart.switch(on) {
                Ok(()) => self.record(|s| s.general.start_with_windows = on),
                Err(error) => Outcome::said(error.sentence(lang)),
            },
            SettingsEffect::ExplorerMenu(on) => match self.ports.menu.switch(on, lang) {
                Ok(()) => self.record(|s| s.general.explorer_menu = on),
                Err(error) => Outcome::said(error.sentence(lang)),
            },
            SettingsEffect::Shortcut(action, shortcut) => self.shortcut(action, shortcut),
            SettingsEffect::Link(tool) => self.link(tool),
            SettingsEffect::Unlink(tool) => self.unlink(tool),
            SettingsEffect::AddCalendar { name, colour, link } => {
                match book.add(&name, colour, link) {
                    Ok(()) => Outcome {
                        added: true,
                        ..Outcome::default()
                    },
                    Err(error) => Outcome::said(error.sentence(lang)),
                }
            }
            SettingsEffect::ChangeCalendar { id, name, colour } => {
                told(book.change(id, &name, colour), lang)
            }
            SettingsEffect::RemoveCalendar(id) => told(book.remove(id), lang),
            SettingsEffect::ClearClipboard => Outcome::handed(Handed::ClearClipboard),
            SettingsEffect::ResetHabits => Outcome::handed(Handed::ResetHabits),
            SettingsEffect::Copy(text) => Outcome::handed(Handed::Copy(text)),
            SettingsEffect::Paste => Outcome::handed(Handed::Paste),
            SettingsEffect::Close => Outcome::handed(Handed::Close),
        }
    }

    /// Stores `settings`. A file that cannot be written keeps the old
    /// ones in force.
    fn change(&mut self, settings: Settings) -> Outcome {
        let lang = self.lang();
        let old = self.document.settings().clone();
        let changes = crate::settings::diff(&old, &settings);
        self.document.set(settings);
        if store::save(&self.ports.data, &self.document).is_err() {
            self.document.set(old);
            return Outcome::said(store::save_failed_sentence(lang));
        }
        Outcome::handed(Handed::Changed(changes))
    }

    fn record(&mut self, set: impl FnOnce(&mut Settings)) -> Outcome {
        let mut settings = self.settings().clone();
        set(&mut settings);
        self.change(settings)
    }

    fn shortcut(&mut self, action: Action, shortcut: Shortcut) -> Outcome {
        let lang = self.lang();
        let old = self.settings().shortcuts.clone();
        let mut settings = self.settings().clone();
        match action {
            Action::Toggle => settings.shortcuts.toggle = shortcut,
            Action::OpenClipboard => settings.shortcuts.clipboard = shortcut,
        }
        self.bindings = self.ports.keys.apply(&settings.shortcuts);
        let refused = self
            .bindings
            .iter()
            .find(|b| b.action == action && b.state != State::Active)
            .and_then(|b| b.problem(lang));
        if let Some(sentence) = refused {
            self.bindings = self.ports.keys.apply(&old);
            return Outcome::said(sentence);
        }
        let outcome = self.change(settings);
        if outcome.sentence.is_some() {
            self.bindings = self.ports.keys.apply(&old);
        }
        outcome
    }

    fn link(&mut self, tool: Tool) -> Outcome {
        let lang = self.lang();
        let Some(places) = link::places(tool, &self.ports.roots) else {
            return Outcome::said(Text::AiToolMissing.get(lang));
        };
        let now = (self.ports.clock)();
        match link::link(tool, &places, &self.ports.exe, &self.ports.data, now) {
            Ok(link::Linked::Full) => Outcome::default(),
            Ok(linked) => Outcome::said(linked.text().get(lang)),
            Err(error) => Outcome::said(error.text().get(lang)),
        }
    }

    fn unlink(&mut self, tool: Tool) -> Outcome {
        let lang = self.lang();
        let now = (self.ports.clock)();
        match link::unlink(tool, &self.ports.data, now) {
            Ok(link::Unlinked::Done) => Outcome::default(),
            Ok(unlinked) => Outcome::said(unlinked.text().get(lang)),
            Err(error) => Outcome::said(error.text().get(lang)),
        }
    }
}

fn told(result: Result<(), crate::calendar::store::StoreError>, lang: Lang) -> Outcome {
    match result {
        Ok(()) => Outcome::default(),
        Err(error) => Outcome::said(error.sentence(lang)),
    }
}

/// The path as the user knows it: from the profile folder where it is
/// under it.
fn short(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(below) => format!("~\\{}", below.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests;
