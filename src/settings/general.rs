//! General behaviour: when the panel shows, which language it speaks,
//! whether it starts with Windows, whether it is in the menu of Explorer
//! and whether it offers finished downloads.

use crate::strings::Lang;

choices! {
    /// When the panel is on screen.
    Mode;
    /// Out of sight until the mouse pushes against the top edge.
    AutoHide => "auto_hide";
    /// The small notch stays on screen.
    AlwaysVisible => "always_visible";
}

choices! {
    /// The language the app speaks.
    Language;
    /// The display language of Windows.
    System => "system";
    Dutch => "nl";
    English => "en";
}

impl Language {
    /// The language to speak, given the one Windows is set to.
    pub const fn resolve(self, windows: Lang) -> Lang {
        match self {
            Self::System => windows,
            Self::Dutch => Lang::Nl,
            Self::English => Lang::En,
        }
    }
}

section! {
    /// How the app behaves in general.
    General, "general";
    /// When the panel is on screen.
    Mode => mode: Mode = Mode::AutoHide;
    /// The language the app speaks.
    Language => language: Language = Language::System;
    /// Whether the app starts when the user signs in to Windows. Off until
    /// the user asks for it: it changes a setting of Windows itself.
    StartWithWindows => start_with_windows: bool = false;
    /// Whether files in Explorer have the app's entries in their menu.
    /// Off until the user asks for it: it changes a setting of Windows
    /// itself. The label of the switch is `Text::SettingExplorerMenu`.
    ExplorerMenu => explorer_menu: bool = false;
    /// Whether the small notch offers to open, keep or convert a download
    /// that has just finished. Off, the folder is not watched.
    OfferDownloads => offer_downloads: bool = true;
    /// Whether the screens of the first run were seen, or skipped. They
    /// show once.
    FirstRunDone => first_run_done: bool = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_follows_windows_unless_one_is_chosen() {
        assert_eq!(Language::System.resolve(Lang::Nl), Lang::Nl);
        assert_eq!(Language::System.resolve(Lang::En), Lang::En);
        assert_eq!(Language::Dutch.resolve(Lang::En), Lang::Nl);
        assert_eq!(Language::English.resolve(Lang::Nl), Lang::En);
    }

    #[test]
    fn the_chosen_languages_are_stored_under_the_codes_of_the_app() {
        assert_eq!(Language::Dutch.code(), Lang::Nl.code());
        assert_eq!(Language::English.code(), Lang::En.code());
    }

    #[test]
    fn every_choice_reads_back_from_its_own_code() {
        for mode in Mode::ALL {
            assert_eq!(Mode::from_code(mode.code()), Some(*mode));
        }
        for language in Language::ALL {
            assert_eq!(Language::from_code(language.code()), Some(*language));
        }
        assert_eq!(Mode::from_code("AUTO_HIDE"), None);
        assert_eq!(Mode::from_code(""), None);
    }
}
