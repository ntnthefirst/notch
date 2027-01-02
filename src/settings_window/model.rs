//! What the window is lent for a frame: the settings, and how things
//! outside them stand. The window keeps none of it, so a switch whose
//! change failed is drawn back where it was by the next frame.

use crate::pages::regional::Regional;
use std::fmt;

use crate::ai::Tool;
use crate::ai::link::Route;
use crate::app::calendar::{AccountEntry, JoinState};
use crate::app::updates::UpdateView;
use crate::look::Obstacle;
use crate::mail::account::Entry;
use crate::notifications::Access;
use crate::pages::ai::Connected;
use crate::settings::Settings;
use crate::smart::counters::AppUsage;
use crate::strings::Lang;

/// One subscribed calendar. Of its link only the host is here: the link
/// itself never reaches the window.
#[derive(Clone, PartialEq, Eq)]
pub struct CalendarEntry {
    pub id: u32,
    pub name: String,
    pub host: String,
    pub colour: u8,
    /// The last fetch failed.
    pub stale: bool,
}

/// Without the name and the host, which are the user's.
impl fmt::Debug for CalendarEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CalendarEntry")
            .field("id", &self.id)
            .field("colour", &self.colour)
            .field("stale", &self.stale)
            .finish_non_exhaustive()
    }
}

/// How an AI tool stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolState {
    pub tool: Tool,
    pub installed: bool,
    pub linked: bool,
    /// A change of the link is being made.
    pub busy: bool,
    /// What the link tells the tool to do, when there is one.
    pub route: Option<Route>,
    /// The files that linking changes, as the user knows them.
    pub files: Vec<String>,
}

/// Everything a frame of the window is drawn from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    pub settings: Settings,
    /// The language Windows is set to.
    pub windows_lang: LangChoice,
    /// How the user's region writes a time.
    pub regional: Regional,
    /// What Windows says: whether it starts the app.
    pub starts_with_windows: bool,
    /// What the registry says: whether Explorer shows the entries.
    pub in_explorer_menu: bool,
    /// Why the shortcut to show and hide, and the one for the clipboard,
    /// do not work. Empty when they do.
    pub shortcut_problems: [Option<String>; 2],
    pub calendars: Vec<CalendarEntry>,
    /// The accounts with calendars, and how adding one stands.
    pub accounts: Vec<AccountEntry>,
    pub joining: JoinState,
    pub tools: Vec<ToolState>,
    /// The address those tools talk to, once it has been looked up.
    pub connection: Option<Connected>,
    /// What the local counters learned, when there are any.
    pub habits: Vec<AppUsage>,
    /// Whether it is remembered that the user waved offers away.
    pub waved_away: bool,
    /// How many items of the clipboard history are pinned.
    pub pinned: usize,
    /// What Windows last said about reading notifications.
    pub notification_access: Option<Access>,
    /// Where the app keeps its files.
    pub data_folder: String,
    /// Why this PC shows no glass, when it does not.
    pub glass: Option<Obstacle>,
    /// The mail accounts, and how each stands.
    pub mail: Vec<Entry>,
    /// Whether there is a newer version of Notch.
    pub updates: UpdateView,
}

/// The language of Windows, Dutch until it is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LangChoice(pub Lang);

impl Default for LangChoice {
    fn default() -> Self {
        Self(Lang::Nl)
    }
}

impl Model {
    /// The language to draw in.
    pub fn lang(&self) -> Lang {
        self.settings.general.language.resolve(self.windows_lang.0)
    }
}
