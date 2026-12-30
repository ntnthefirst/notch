//! The window with the settings, starting with Windows, and the menu of
//! Explorer.
//!
//! Not connected: it starts nothing yet.

use super::{Part, Start, With};
use crate::autostart::RunKey;
use crate::explorer_menu::Classes;

pub struct Tools {
    pub run_key: Box<dyn RunKey>,
    pub classes: Box<dyn Classes>,
}

pub struct Settings;

impl Settings {
    pub fn connect(_: Tools, _: &mut Start<'_>) -> Self {
        Self
    }

    /// Shows the window. Returns whether there is one; the panel opens
    /// otherwise.
    pub fn show(&mut self, _: &mut With<'_>) -> bool {
        false
    }
}

impl Part for Settings {}
