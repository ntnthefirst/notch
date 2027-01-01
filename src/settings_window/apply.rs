//! Carries out what the window asks, against ports: the settings file,
//! the run key, the Explorer menu, the shortcuts and the calendars. A port
//! that fails leaves the setting as it was, so the switch falls back, and
//! gives one sentence to show. Linking the AI tools is handed back to the
//! app: the AI page does the same, and two writers of those files must
//! never exist.

mod book;

use crate::pages::regional::Regional;
use std::path::Path;

pub use book::Book;

use super::effect::SettingsEffect;
use super::model::{LangChoice, Model, ToolState};
use crate::ai::connection::Share;
use crate::app::updates::UpdateView;
use crate::autostart::Autostart;
use crate::explorer_menu::ExplorerMenu;
use crate::hotkeys::{Action, Binding, Bindings, State};
use crate::mail::account::Wish;
use crate::pages::ai::{AiEffect, LinkState, ToolLink};
use crate::pages::{Copied, Link};
use crate::settings::pages::Page;
use crate::settings::shortcut::Shortcut;
use crate::settings::shortcuts::{Shortcuts, registered};
use crate::settings::store;
use crate::settings::{Change, Document, Settings};
use crate::smart::counters::AppUsage;
use crate::storage::DataDir;
use crate::strings::Lang;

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
    /// What Windows calls the app with this program name, such as
    /// [`app_name::of`](crate::platform::app_name::of).
    pub app_name: fn(&str) -> Option<String>,
    /// The profile folder, to shorten the paths shown.
    pub home: Option<std::path::PathBuf>,
    pub keys: Box<dyn Keys>,
}

/// What is left for the app to do after a request.
#[derive(Debug, PartialEq)]
pub enum Handed {
    /// The settings were stored; these differ from before.
    Changed(Vec<Change>),
    ClearClipboard,
    ResetHabits,
    /// For [`AiPart::carry_out`](crate::app::ai::AiPart::carry_out).
    Ai(AiEffect),
    /// For [`AiPart::share`](crate::app::ai::AiPart::share).
    Share(Share),
    Copy(Copied),
    Paste,
    ShowPage(Page),
    OpenSite(&'static str),
    Close,
    /// Adds or removes a mail account.
    Mail(Wish),
    OpenLink(Link),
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
    regional: Regional,
    bindings: Vec<Binding>,
}

impl Backend {
    /// `bindings` is how the shortcuts stand now.
    pub fn new(ports: Ports, document: Document, windows: Lang, bindings: Vec<Binding>) -> Self {
        Self {
            ports,
            document,
            windows_lang: windows,
            regional: Regional::USUAL,
            bindings,
        }
    }

    /// How Windows now writes times and dates.
    pub fn follow(&mut self, regional: Regional) {
        self.regional = regional;
    }

    pub fn settings(&self) -> &Settings {
        self.document.settings()
    }

    /// Takes over what changed elsewhere, so that the next change the
    /// window makes does not undo it.
    pub fn adopt(&mut self, settings: &Settings, bindings: Vec<Binding>) {
        self.document.set(settings.clone());
        self.bindings = bindings;
    }

    /// Windows may speak another language now, or another one was chosen:
    /// the window follows, and so does the menu of Explorer when the user
    /// has it switched on. Returns why the menu could not.
    pub fn speak(&mut self, windows: Lang) -> Option<String> {
        self.windows_lang = windows;
        if !self.settings().general.explorer_menu {
            return None;
        }
        let lang = self.lang();
        let done = self.ports.menu.translate(lang);
        done.err().map(|error| error.sentence(lang))
    }

    /// The language of every sentence for the window.
    pub fn lang(&self) -> Lang {
        self.settings().general.language.resolve(self.windows_lang)
    }

    /// What the window is drawn from. `habits` is what the local counters
    /// learned, `tools` how the AI part says the links stand. What it says
    /// of the address is for the caller to add.
    pub fn model(&self, book: &dyn Book, habits: Vec<AppUsage>, tools: &[ToolLink]) -> Model {
        let lang = self.lang();
        let problem = |action: Action| {
            let binding = self.bindings.iter().find(|b| b.action == action)?;
            binding.problem(lang).or_else(|| binding.warning(lang))
        };
        let status = self.ports.autostart.status();
        Model {
            settings: self.settings().clone(),
            windows_lang: LangChoice(self.windows_lang),
            regional: self.regional,
            starts_with_windows: status.is_ok_and(|status| status.is_on()),
            in_explorer_menu: self.ports.menu.is_enabled(lang).unwrap_or(false),
            shortcut_problems: Action::ALL.map(problem),
            calendars: book.entries(),
            accounts: book.accounts(),
            joining: book.joining(),
            tools: tools
                .iter()
                .filter_map(|link| tool(link, self.ports.home.as_deref()))
                .collect(),
            habits: habits.into_iter().map(|usage| self.named(usage)).collect(),
            connection: None,
            waved_away: false,
            pinned: 0,
            notification_access: None,
            data_folder: self.ports.data.root().display().to_string(),
            glass: None,
            mail: Vec::new(),
            updates: UpdateView::default(),
        }
    }

    /// `usage` under the name people know the app by, or its program name
    /// with a capital.
    fn named(&self, mut usage: AppUsage) -> AppUsage {
        let known = (self.ports.app_name)(&usage.app);
        usage.app = known.unwrap_or_else(|| capital(&usage.app));
        usage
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
            SettingsEffect::Ai(effect) => Outcome::handed(Handed::Ai(effect)),
            SettingsEffect::Share(form) => Outcome::handed(Handed::Share(form)),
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
            SettingsEffect::Account(act) => match book.manage(act) {
                Ok(()) => Outcome::default(),
                Err(text) => Outcome::said(text.get(lang)),
            },
            SettingsEffect::SyncCalendars => {
                book.sync();
                Outcome::default()
            }
            SettingsEffect::OpenSite(site) => Outcome::handed(Handed::OpenSite(site)),
            SettingsEffect::ClearClipboard => Outcome::handed(Handed::ClearClipboard),
            SettingsEffect::ResetHabits => Outcome::handed(Handed::ResetHabits),
            SettingsEffect::Copy(text) => Outcome::handed(Handed::Copy(text)),
            SettingsEffect::Paste => Outcome::handed(Handed::Paste),
            SettingsEffect::ShowPage(page) => Outcome::handed(Handed::ShowPage(page)),
            SettingsEffect::Close => Outcome::handed(Handed::Close),
            SettingsEffect::Mail(wish) => Outcome::handed(Handed::Mail(wish)),
            SettingsEffect::OpenLink(link) => Outcome::handed(Handed::OpenLink(link)),
            // The window does the one by itself, and the part that has the
            // updates the other: neither is passed on to here.
            SettingsEffect::Window(_) | SettingsEffect::Update(_) => Outcome::default(),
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

    fn shortcut(&mut self, action: Action, shortcut: Option<Shortcut>) -> Outcome {
        let lang = self.lang();
        let old = registered(self.settings());
        let mut settings = self.settings().clone();
        match action {
            Action::Toggle => settings.shortcuts.toggle = shortcut,
            Action::OpenClipboard => settings.shortcuts.clipboard = shortcut,
        }
        self.bindings = self.ports.keys.apply(&registered(&settings));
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
}

fn told(result: Result<(), crate::calendar::store::StoreError>, lang: Lang) -> Outcome {
    match result {
        Ok(()) => Outcome::default(),
        Err(error) => Outcome::said(error.sentence(lang)),
    }
}

fn capital(name: &str) -> String {
    let mut letters = name.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// How one tool stands, once it has been looked up.
fn tool(link: &ToolLink, home: Option<&Path>) -> Option<ToolState> {
    let state = link.state?;
    let files = link.changes.iter();
    Some(ToolState {
        tool: link.tool,
        installed: state != LinkState::NotFound,
        linked: matches!(state, LinkState::On { .. }),
        busy: link.busy,
        route: link.route,
        files: files.map(|c| short(Path::new(&c.file), home)).collect(),
    })
}

/// The path as the user knows it: from the profile folder where it is
/// under it.
fn short(path: &Path, home: Option<&Path>) -> String {
    let said = match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(below) => format!("~\\{}", below.display()),
        None => path.display().to_string(),
    };
    said.replace('/', "\\")
}

#[cfg(test)]
mod tests;
