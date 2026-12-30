//! A way to reach the panel for what stands on it. It holds the panel
//! loosely: once the panel is gone its calls do nothing.

use std::rc::Weak;

use super::clock::Tick;
use super::controller::{Command, Controller};
use super::desk::Desk;
use super::handler::Core;
use crate::platform::window::WindowId;
use crate::reveal::State;
use crate::settings::pages::Page;

/// Asks things of the panel. Every call may come at any time on the
/// thread of the panel, also while the panel is at work.
#[derive(Clone)]
pub struct Remote {
    pub(super) core: Weak<Core>,
    pub(super) window: WindowId,
}

impl Remote {
    /// The window of the panel.
    pub const fn window(&self) -> WindowId {
        self.window
    }

    /// Something on the panel changed: draws it, when the panel shows.
    pub fn redraw(&self) {
        self.drive(|controller, now, _| controller.redraw(now));
    }

    /// Opens the panel on whatever page it shows.
    pub fn open(&self) {
        self.coming_out();
        self.drive(Controller::open);
    }

    /// Opens the panel on this page.
    pub fn open_page(&self, page: Page) {
        self.coming_out();
        self.drive(|controller, now, desk| controller.open_page(now, desk, page));
    }

    /// The user is done with the open panel.
    pub fn close(&self) {
        self.drive(Controller::close);
    }

    /// Something wants to be seen on the small notch (`true`), or has
    /// been. Until then the notch shows, unless the user put it away or a
    /// full-screen app is in front.
    pub fn notice(&self, on: bool) {
        if on {
            self.coming_out();
        }
        self.drive(|controller, now, desk| controller.notice(now, desk, on));
    }

    /// Takes the keyboard, as [`Panel`](super::Panel) describes it.
    pub fn take_focus_for_typing(&self) -> bool {
        self.core
            .upgrade()
            .is_some_and(|core| core.take_keyboard(self.window))
    }

    /// Gives the keyboard back to the window it was taken from.
    pub fn give_focus_back(&self) {
        if let Some(core) = self.core.upgrade() {
            core.return_keyboard(self.window);
        }
    }

    /// What shows, and why nothing shows when nothing does.
    pub fn state(&self) -> State {
        self.core
            .upgrade()
            .map_or(State::Hidden, |core| core.state())
    }

    fn coming_out(&self) {
        if let Some(core) = self.core.upgrade() {
            core.coming_out();
        }
    }

    fn drive(&self, act: impl FnOnce(&mut Controller, Tick, &dyn Desk) -> Vec<Command>) {
        if let Some(core) = self.core.upgrade() {
            core.drive(self.window, act);
        }
    }
}
