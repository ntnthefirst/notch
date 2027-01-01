//! Shortcuts that work anywhere on the desktop.
//!
//! The settings name a key combination for each [`Action`]. [`Bindings`]
//! keeps what Windows has registered in step with them and says, for each
//! action, whether its shortcut works: another program may hold it, and a
//! shortcut on Ctrl+Alt can take a character away from the keyboard.
//! [`GlobalShortcuts`] ties that to the service window, where Windows
//! reports a pressed shortcut, and passes the action on.
//!
//! Registering goes through [`Hotkeys`]. A test profile gets the fake, so
//! no test ever claims a real key combination.

mod bindings;
#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod listener;
mod system;

use crate::settings::shortcut::Shortcut;
use crate::settings::shortcuts::Shortcuts;

pub use bindings::{Binding, Bindings, State};
pub use listener::GlobalShortcuts;
pub use system::SystemHotkeys;

/// What a global shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Hides the panel and brings it back.
    Toggle,
    /// Opens the clipboard page.
    OpenClipboard,
}

impl Action {
    pub const ALL: [Self; 2] = [Self::Toggle, Self::OpenClipboard];

    /// Where this action stands in [`Action::ALL`].
    const fn index(self) -> usize {
        match self {
            Self::Toggle => 0,
            Self::OpenClipboard => 1,
        }
    }

    /// The number under which the shortcut is registered, and which
    /// Windows reports when it is pressed.
    pub const fn id(self) -> i32 {
        match self {
            Self::Toggle => 1,
            Self::OpenClipboard => 2,
        }
    }

    /// The action registered under a number that Windows reported.
    pub fn from_id(id: usize) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|action| usize::try_from(action.id()) == Ok(id))
    }

    /// The shortcut the settings give this action, if they give it one.
    pub const fn shortcut(self, shortcuts: &Shortcuts) -> Option<Shortcut> {
        match self {
            Self::Toggle => shortcuts.toggle,
            Self::OpenClipboard => shortcuts.clipboard,
        }
    }
}

/// Why a shortcut could not be registered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Another program holds the combination.
    Taken,
    /// Windows refused for another reason, with this error code.
    Other(u32),
}

/// The table in which Windows keeps the global shortcuts.
pub trait Hotkeys {
    /// Claims `shortcut` for `action`, on the whole desktop.
    fn register(&mut self, action: Action, shortcut: Shortcut) -> Result<(), Refusal>;
    /// Gives the shortcut of `action` back. Fine when it holds none.
    fn unregister(&mut self, action: Action);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_has_a_number_of_its_own_that_leads_back_to_it() {
        for (index, action) in Action::ALL.into_iter().enumerate() {
            assert_eq!(action.index(), index);
            assert!(action.id() > 0);
            assert_eq!(Action::from_id(action.id() as usize), Some(action));
        }
        assert_ne!(Action::Toggle.id(), Action::OpenClipboard.id());
    }

    #[test]
    fn other_numbers_are_no_action() {
        assert_eq!(Action::from_id(0), None);
        assert_eq!(Action::from_id(3), None);
        assert_eq!(Action::from_id(usize::MAX), None);
    }

    #[test]
    fn each_action_reads_its_own_setting() {
        let shortcuts = Shortcuts::default();
        assert_eq!(Action::Toggle.shortcut(&shortcuts), Some(Shortcut::TOGGLE));
        assert_eq!(
            Action::OpenClipboard.shortcut(&shortcuts),
            Some(Shortcut::CLIPBOARD)
        );
    }
}
