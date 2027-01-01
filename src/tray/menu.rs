//! What the menu of the tray icon offers. Pure: no Windows calls.

use crate::strings::{Lang, Text};

/// What the user asked for through the tray icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Open the panel.
    Open,
    /// Hide the panel, or bring it back when it is hidden: what the
    /// shortcut for hiding does.
    Toggle,
    /// Open the settings.
    Settings,
    /// Open what the settings tell about a newer version.
    Update,
    /// End the app.
    Quit,
}

impl Command {
    pub const ALL: [Self; 5] = [
        Self::Open,
        Self::Toggle,
        Self::Settings,
        Self::Update,
        Self::Quit,
    ];

    /// The number of this command in a menu. Never 0, which stands for a
    /// menu that was dismissed.
    pub const fn number(self) -> u32 {
        match self {
            Self::Open => 1,
            Self::Toggle => 2,
            Self::Settings => 3,
            Self::Quit => 4,
            Self::Update => 5,
        }
    }

    /// The command with this number in a menu.
    pub fn from_number(number: u32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|command| command.number() == number)
    }
}

/// One line of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Item {
        command: Command,
        label: &'static str,
    },
    Separator,
}

/// The menu of the tray icon, top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub entries: Vec<Entry>,
    /// What a click on the icon itself does; shown as the main choice.
    pub default: Command,
}

impl Menu {
    /// The menu while the panel is hidden or not, in a language.
    pub fn build(hidden: bool, lang: Lang) -> Self {
        let item = |command, text: Text| Entry::Item {
            command,
            label: text.get(lang),
        };
        let toggle = if hidden {
            Text::TrayRestore
        } else {
            Text::TrayHide
        };
        Self {
            entries: vec![
                item(Command::Open, Text::TrayOpen),
                item(Command::Toggle, toggle),
                item(Command::Settings, Text::TraySettings),
                Entry::Separator,
                item(Command::Quit, Text::TrayQuit),
            ],
            default: Command::Open,
        }
    }

    /// The same menu while there is a newer version of Notch, with an
    /// entry for that below the settings.
    pub fn with_newer(mut self, lang: Lang) -> Self {
        let update = Entry::Item {
            command: Command::Update,
            label: Text::UpdateMark.get(lang),
        };
        let quit = self.entries.iter().position(|one| *one == Entry::Separator);
        let at = quit.unwrap_or(self.entries.len());
        self.entries.insert(at, update);
        self
    }

    /// The label of a command, if the menu offers it.
    pub fn label(&self, wanted: Command) -> Option<&'static str> {
        self.entries.iter().find_map(|entry| match *entry {
            Entry::Item { command, label } if command == wanted => Some(label),
            _ => None,
        })
    }
}

/// What the icon says when the mouse rests on it.
pub const fn tooltip(hidden: bool, lang: Lang) -> &'static str {
    if hidden {
        Text::TrayTooltipHidden.get(lang)
    } else {
        Text::TrayTooltip.get(lang)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands(menu: &Menu) -> Vec<Option<Command>> {
        menu.entries
            .iter()
            .map(|entry| match *entry {
                Entry::Item { command, .. } => Some(command),
                Entry::Separator => None,
            })
            .collect()
    }

    #[test]
    fn the_menu_offers_open_hide_settings_and_quit_in_that_order() {
        let menu = Menu::build(false, Lang::Nl);
        assert_eq!(
            commands(&menu),
            [
                Some(Command::Open),
                Some(Command::Toggle),
                Some(Command::Settings),
                None,
                Some(Command::Quit)
            ]
        );
        assert_eq!(menu.default, Command::Open);
    }

    #[test]
    fn a_newer_version_has_an_entry_below_the_settings() {
        let plain = Menu::build(false, Lang::Nl);
        assert_eq!(plain.label(Command::Update), None);
        let menu = plain.with_newer(Lang::Nl);
        assert_eq!(menu.label(Command::Update), Some("Nieuwe versie\u{2026}"));
        assert_eq!(
            commands(&menu)[2..],
            [
                Some(Command::Settings),
                Some(Command::Update),
                None,
                Some(Command::Quit)
            ]
        );
    }

    #[test]
    fn the_labels_are_dutch_or_english() {
        let dutch = Menu::build(false, Lang::Nl);
        assert_eq!(dutch.label(Command::Open), Some("Openen"));
        assert_eq!(dutch.label(Command::Toggle), Some("Verbergen"));
        assert_eq!(dutch.label(Command::Settings), Some("Instellingen"));
        assert_eq!(dutch.label(Command::Quit), Some("Afsluiten"));

        let english = Menu::build(false, Lang::En);
        assert_eq!(english.label(Command::Open), Some("Open"));
        assert_eq!(english.label(Command::Toggle), Some("Hide"));
        assert_eq!(english.label(Command::Settings), Some("Settings"));
        assert_eq!(english.label(Command::Quit), Some("Quit"));
    }

    #[test]
    fn a_hidden_panel_is_offered_back_instead_of_hidden() {
        assert_eq!(
            Menu::build(true, Lang::Nl).label(Command::Toggle),
            Some("Weer tonen")
        );
        assert_eq!(
            Menu::build(true, Lang::En).label(Command::Toggle),
            Some("Show again")
        );
        // The rest of the menu is the same either way.
        let (hidden, shown) = (Menu::build(true, Lang::Nl), Menu::build(false, Lang::Nl));
        assert_eq!(commands(&hidden), commands(&shown));
        assert_eq!(hidden.label(Command::Quit), shown.label(Command::Quit));
    }

    #[test]
    fn every_command_has_a_number_of_its_own_that_leads_back_to_it() {
        for (index, command) in Command::ALL.into_iter().enumerate() {
            assert_ne!(command.number(), 0);
            assert_eq!(Command::from_number(command.number()), Some(command));
            let earlier = &Command::ALL[..index];
            assert!(
                earlier
                    .iter()
                    .all(|other| other.number() != command.number())
            );
        }
        assert_eq!(Command::from_number(0), None);
        assert_eq!(Command::from_number(6), None);
    }

    #[test]
    fn every_command_is_on_the_menu() {
        let menu = Menu::build(false, Lang::En).with_newer(Lang::En);
        for command in Command::ALL {
            assert!(menu.label(command).is_some(), "{command:?}");
        }
    }

    #[test]
    fn the_tooltip_says_when_the_panel_is_hidden() {
        assert_eq!(tooltip(false, Lang::Nl), "Notch");
        assert_eq!(tooltip(true, Lang::Nl), "Notch is verborgen");
        assert_eq!(tooltip(true, Lang::En), "Notch is hidden");
    }
}
