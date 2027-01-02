//! Keeps the registered shortcuts in step with the settings, and reports
//! on each of them.

use super::{Action, Hotkeys, Refusal};
use crate::settings::shortcut::{AltGrClash, Shortcut, altgr_clashes, clash_sentence};
use crate::settings::shortcuts::Shortcuts;
use crate::strings::{Lang, Text};

/// Whether the shortcut of an action works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Registered: pressing it reaches the app.
    Active,
    /// Another program holds the combination.
    Taken,
    /// An earlier action of the app has the same combination.
    Duplicate,
    /// Windows refused, with this error code.
    Refused(u32),
}

/// One action, the shortcut the settings give it, and how that went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub action: Action,
    pub shortcut: Shortcut,
    pub state: State,
    /// The characters the shortcut takes away from the keyboard, because
    /// AltGr and Ctrl+Alt are the same to Windows.
    pub lost: Vec<AltGrClash>,
}

impl Binding {
    /// Why the shortcut does not work, for the user. `None` when it does.
    pub fn problem(&self, lang: Lang) -> Option<String> {
        let shortcut = self.shortcut;
        match self.state {
            State::Active => None,
            State::Taken => Some(format!("{}: {shortcut}", Text::ShortcutTaken.get(lang))),
            State::Duplicate => Some(format!("{}: {shortcut}", Text::ShortcutDuplicate.get(lang))),
            State::Refused(code) => Some(format!(
                "{}: {shortcut} ({code})",
                Text::ShortcutRefused.get(lang)
            )),
        }
    }

    /// The warning about characters that can no longer be typed, for the
    /// user. `None` when the shortcut costs nothing.
    pub fn warning(&self, lang: Lang) -> Option<String> {
        clash_sentence(&self.lost, lang)
    }
}

/// The shortcuts the app holds with Windows. They are given back when this
/// value is dropped.
pub struct Bindings {
    port: Box<dyn Hotkeys>,
    /// What is registered now, per action.
    held: [Option<Shortcut>; Action::ALL.len()],
}

impl Bindings {
    /// Holds nothing until [`Bindings::apply`].
    pub fn new(port: Box<dyn Hotkeys>) -> Self {
        Self {
            port,
            held: [None; Action::ALL.len()],
        }
    }

    /// Makes what is registered match the settings, at once, and reports
    /// on every action that has a shortcut. A shortcut that did not change is left as it is; one
    /// that failed before is tried again.
    pub fn apply(&mut self, shortcuts: &Shortcuts) -> Vec<Binding> {
        let wanted = Action::ALL.map(|action| action.shortcut(shortcuts));
        let repeats =
            |index: usize| wanted[index].is_some() && wanted[..index].contains(&wanted[index]);

        // Everything that goes is given back before anything is claimed,
        // so two actions can swap their shortcuts.
        for action in Action::ALL {
            let index = action.index();
            let stays = self.held[index] == wanted[index] && !repeats(index);
            if self.held[index].is_some() && !stays {
                self.port.unregister(action);
                self.held[index] = None;
            }
        }

        Action::ALL
            .into_iter()
            .filter_map(|action| {
                let index = action.index();
                let shortcut = wanted[index]?;
                let state = if repeats(index) {
                    State::Duplicate
                } else {
                    self.claim(action, shortcut)
                };
                Some(Binding {
                    action,
                    shortcut,
                    state,
                    lost: altgr_clashes(&shortcut),
                })
            })
            .collect()
    }

    fn claim(&mut self, action: Action, shortcut: Shortcut) -> State {
        let index = action.index();
        if self.held[index] == Some(shortcut) {
            return State::Active;
        }
        match self.port.register(action, shortcut) {
            Ok(()) => {
                self.held[index] = Some(shortcut);
                State::Active
            }
            Err(Refusal::Taken) => State::Taken,
            Err(Refusal::Other(code)) => State::Refused(code),
        }
    }

    /// Whether pressing the shortcut of `action` reaches the app now.
    pub fn is_active(&self, action: Action) -> bool {
        self.held[action.index()].is_some()
    }

    /// Gives every shortcut back.
    pub fn release(&mut self) {
        for action in Action::ALL {
            if self.held[action.index()].take().is_some() {
                self.port.unregister(action);
            }
        }
    }
}

impl Drop for Bindings {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests;
