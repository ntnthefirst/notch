//! The sections of the window. Each one says what it is made of and what
//! its controls do.

mod about;
mod accounts;
mod ai;
mod appearance;
mod calendar;
mod focus;
mod general;
mod home;
mod mail;
mod notifications;
mod pages;
mod privacy;

use super::block::Block;
use super::effect::SettingsEffect;
use super::model::Model;
use super::state::State;
use crate::icons::Icon;
use crate::settings::Settings;
use crate::strings::{Lang, Text};
use crate::ui::Id;

pub(super) use pages::{dragged, handles};

/// One entry of the list on the left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    General,
    Appearance,
    Home,
    Pages,
    Calendar,
    Mail,
    Notifications,
    Focus,
    Ai,
    Privacy,
    About,
}

impl Section {
    pub const ALL: [Self; 11] = [
        Self::General,
        Self::Appearance,
        Self::Home,
        Self::Pages,
        Self::Calendar,
        Self::Mail,
        Self::Notifications,
        Self::Focus,
        Self::Ai,
        Self::Privacy,
        Self::About,
    ];

    pub const fn title(self) -> Text {
        match self {
            Self::General => Text::PrefsGeneral,
            Self::Appearance => Text::PrefsAppearance,
            Self::Home => Text::PrefsHome,
            Self::Pages => Text::PrefsPages,
            Self::Calendar => Text::PrefsCalendar,
            Self::Mail => Text::PageMail,
            Self::Notifications => Text::PrefsNotifications,
            Self::Focus => Text::PrefsFocus,
            Self::Ai => Text::PrefsAi,
            Self::Privacy => Text::PrefsPrivacy,
            Self::About => Text::PrefsAbout,
        }
    }

    pub(super) const fn icon(self) -> Icon {
        match self {
            Self::General => Icon::Settings,
            Self::Appearance => Icon::Color,
            Self::Home => Icon::Home,
            Self::Pages => Icon::Widgets,
            Self::Calendar => Icon::Calendar,
            Self::Mail => Icon::Mail,
            Self::Notifications => Icon::Bell,
            Self::Focus => Icon::Focus,
            Self::Ai => Icon::Ai,
            Self::Privacy => Icon::Shield,
            Self::About => Icon::Info,
        }
    }
}

/// What a section is built from.
pub(super) struct Cx<'a> {
    pub(super) model: &'a Model,
    pub(super) state: &'a State,
    pub(super) lang: Lang,
}

impl Cx<'_> {
    pub(super) fn say(&self, text: Text) -> String {
        text.get(self.lang).to_owned()
    }

    pub(super) fn head(&self, text: Text) -> Block {
        Block::Head(self.say(text))
    }
}

/// What a control may change besides the window's own state.
pub(super) struct Act<'a> {
    pub(super) model: &'a Model,
    pub(super) state: &'a mut State,
    pub(super) out: &'a mut Vec<SettingsEffect>,
}

impl Act<'_> {
    /// Asks for these settings: a copy of the current ones with `change`.
    pub(super) fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.model.settings.clone();
        change(&mut settings);
        if settings != self.model.settings {
            self.out.push(SettingsEffect::Change(Box::new(settings)));
        }
    }
}

pub(super) fn blocks(section: Section, cx: &Cx<'_>) -> Vec<Block> {
    match section {
        Section::General => general::blocks(cx),
        Section::Appearance => appearance::blocks(cx),
        Section::Home => home::blocks(cx),
        Section::Pages => pages::blocks(cx),
        Section::Calendar => calendar::blocks(cx),
        Section::Mail => mail::blocks(cx),
        Section::Notifications => notifications::blocks(cx),
        Section::Focus => focus::blocks(cx),
        Section::Ai => ai::blocks(cx),
        Section::Privacy => privacy::blocks(cx),
        Section::About => about::blocks(cx),
    }
}

/// A control of the section on screen was used.
pub(super) fn activate(section: Section, id: Id, act: &mut Act<'_>) {
    match section {
        Section::General => general::activate(id, act),
        Section::Appearance => appearance::activate(id, act),
        Section::Home => home::activate(id, act),
        Section::Pages => pages::activate(id, act),
        Section::Calendar => calendar::activate(id, act),
        Section::Mail => mail::activate(id, act),
        Section::Notifications => notifications::activate(id, act),
        Section::Focus => focus::activate(id, act),
        Section::Ai => ai::activate(id, act),
        Section::Privacy => privacy::activate(id, act),
        Section::About => about::activate(id, act),
    }
}

/// Enter was pressed in a field of the section on screen.
pub(super) fn entered(section: Section, field: Id, act: &mut Act<'_>) {
    match section {
        Section::Calendar => calendar::entered(field, act),
        Section::Mail => mail::entered(field, act),
        Section::Focus => focus::entered(field, act),
        _ => {}
    }
}

pub(super) use accounts::leave as leave_account;
#[cfg(all(test, feature = "dev"))]
pub(super) use accounts::sites as account_sites;

/// The segment of `group` that `id` is, out of `count`.
pub(super) fn segment(id: Id, group: Id, count: usize) -> Option<usize> {
    (0..count).find(|&n| group.item(n as u64) == id)
}
