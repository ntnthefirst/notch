//! What the window asks the app to do.

use std::fmt;

use crate::ai::connection::Share;
use crate::app::calendar::AccountAct;
use crate::app::updates::UpdateAct;
use crate::hotkeys::Action;
use crate::mail::account::Wish;
use crate::pages::ai::AiEffect;
use crate::pages::{Copied, Link};
use crate::platform::protect::SecretLink;
use crate::settings::Settings;
use crate::settings::pages::Page;
use crate::settings::shortcut::Shortcut;

/// What the title bar asks of the window besides closing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAct {
    Minimize,
    /// Fill the display, or go back to the size before that.
    Maximize,
}

#[derive(Clone, PartialEq, Eq)]
pub enum SettingsEffect {
    /// Store these settings and apply what differs.
    Change(Box<Settings>),
    StartWithWindows(bool),
    ExplorerMenu(bool),
    /// Register this shortcut; keep the old one when that fails.
    Shortcut(Action, Option<Shortcut>),
    /// Link or unlink a tool, or change the address tools talk to.
    Ai(AiEffect),
    /// Put the connection for AI tools on the clipboard, in this form.
    Share(Share),
    AddCalendar {
        name: String,
        colour: u8,
        link: SecretLink,
    },
    ChangeCalendar {
        id: u32,
        name: String,
        colour: u8,
    },
    RemoveCalendar(u32),
    Account(AccountAct),
    /// Bring every calendar up to date.
    SyncCalendars,
    /// Open this page of a provider in the browser.
    OpenSite(&'static str),
    ClearClipboard,
    ResetHabits,
    /// Put this on the clipboard.
    Copy(Copied),
    /// Read the clipboard and hand it back as pasted text.
    Paste,
    /// Open the panel on this page.
    ShowPage(Page),
    /// Close the window.
    Close,
    Window(WindowAct),
    /// Add or remove a mail account.
    Mail(Wish),
    /// Open a page of a provider in the browser.
    OpenLink(Link),
    /// Look for a newer version, or put it in place.
    Update(UpdateAct),
}

/// Names what is asked and nothing the user wrote.
impl fmt::Debug for SettingsEffect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Change(_) => f.write_str("Change(..)"),
            Self::StartWithWindows(on) => write!(f, "StartWithWindows({on})"),
            Self::ExplorerMenu(on) => write!(f, "ExplorerMenu({on})"),
            Self::Shortcut(action, shortcut) => write!(f, "Shortcut({action:?}, {shortcut:?})"),
            Self::Ai(effect) => write!(f, "Ai({effect:?})"),
            Self::Share(form) => write!(f, "Share({form:?})"),
            Self::AddCalendar { colour, .. } => write!(f, "AddCalendar(colour {colour})"),
            Self::ChangeCalendar { id, .. } => write!(f, "ChangeCalendar({id})"),
            Self::RemoveCalendar(id) => write!(f, "RemoveCalendar({id})"),
            Self::Account(act) => write!(f, "Account({act:?})"),
            Self::SyncCalendars => f.write_str("SyncCalendars"),
            Self::OpenSite(site) => write!(f, "OpenSite({site})"),
            Self::ClearClipboard => f.write_str("ClearClipboard"),
            Self::ResetHabits => f.write_str("ResetHabits"),
            Self::Copy(_) => f.write_str("Copy(..)"),
            Self::Paste => f.write_str("Paste"),
            Self::ShowPage(page) => write!(f, "ShowPage({page:?})"),
            Self::Close => f.write_str("Close"),
            Self::Window(act) => write!(f, "Window({act:?})"),
            // Both leave out what was typed.
            Self::Mail(wish) => write!(f, "Mail({wish:?})"),
            Self::OpenLink(link) => write!(f, "{link:?}"),
            Self::Update(act) => write!(f, "Update({act:?})"),
        }
    }
}
