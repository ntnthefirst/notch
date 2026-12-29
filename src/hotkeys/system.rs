//! The real table: shortcuts registered with Windows for the service
//! window.

use super::{Action, Hotkeys, Refusal};
use crate::platform::hotkey;
use crate::platform::service_window::Handle;
use crate::settings::shortcut::Shortcut;

/// Registers shortcuts with Windows, which then reports them to the
/// service window. Making this value registers nothing.
pub struct SystemHotkeys {
    window: Handle,
}

impl SystemHotkeys {
    pub fn new(window: Handle) -> Self {
        Self { window }
    }
}

impl Hotkeys for SystemHotkeys {
    fn register(&mut self, action: Action, shortcut: Shortcut) -> Result<(), Refusal> {
        hotkey::register(self.window.raw(), action.id(), shortcut).map_err(|code| {
            if code == hotkey::ALREADY_REGISTERED {
                Refusal::Taken
            } else {
                Refusal::Other(code)
            }
        })
    }

    fn unregister(&mut self, action: Action) {
        hotkey::unregister(self.window.raw(), action.id());
    }
}
