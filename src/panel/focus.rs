//! Borrowing the keyboard. The panel never takes it by itself. A page that
//! needs typing asks for it, and when the typing is over the window the
//! user was working in gets it back.

use super::desk::Desk;
use crate::platform::window::WindowId;

/// Remembers whose keyboard the panel has borrowed.
#[derive(Debug, Default)]
pub struct Borrowed {
    from: Option<WindowId>,
    held: bool,
}

impl Borrowed {
    /// Takes the keyboard for `own`, remembering which window had it.
    /// Returns whether the panel has it now.
    pub fn take(&mut self, desk: &dyn Desk, own: WindowId) -> bool {
        if self.held {
            return true;
        }
        let before = desk.foreground().filter(|window| *window != own);
        if !desk.give_keyboard_to(own) {
            return false;
        }
        self.from = before;
        self.held = true;
        true
    }

    /// Gives the keyboard back to the window it was taken from. When the
    /// user has moved on to another window in the meantime, that choice
    /// stands and nothing is done.
    pub fn give_back(&mut self, desk: &dyn Desk, own: WindowId) {
        if !std::mem::take(&mut self.held) {
            return;
        }
        let Some(before) = self.from.take() else {
            return;
        };
        if desk.foreground() == Some(own) {
            desk.give_keyboard_to(before);
        }
    }

    /// The keyboard went to another window without the panel giving it:
    /// the user moved on, and there is nothing left to give back.
    pub fn lost(&mut self) {
        self.held = false;
        self.from = None;
    }

    /// Whether the panel took the keyboard and has not given it back.
    pub fn held(&self) -> bool {
        self.held
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::desk::ScriptedDesk;
    use crate::platform::display::Monitor;
    use crate::platform::px::PxRect;

    const OWN: WindowId = WindowId::from_raw(10);
    const EDITOR: WindowId = WindowId::from_raw(20);
    const BROWSER: WindowId = WindowId::from_raw(30);

    fn desk() -> ScriptedDesk {
        let bounds = PxRect::new(0, 0, 1920, 1080);
        let desk = ScriptedDesk::with(Monitor {
            bounds,
            work: bounds,
            dpi: 96,
        });
        desk.foreground.set(Some(EDITOR));
        desk
    }

    #[test]
    fn the_keyboard_goes_back_to_where_it_came_from() {
        let desk = desk();
        let mut borrowed = Borrowed::default();
        assert!(borrowed.take(&desk, OWN));
        assert!(borrowed.held());
        assert_eq!(desk.foreground.get(), Some(OWN));
        borrowed.give_back(&desk, OWN);
        assert!(!borrowed.held());
        assert_eq!(desk.foreground.get(), Some(EDITOR));
    }

    #[test]
    fn taking_twice_remembers_the_first_window() {
        let desk = desk();
        let mut borrowed = Borrowed::default();
        assert!(borrowed.take(&desk, OWN));
        assert!(borrowed.take(&desk, OWN));
        borrowed.give_back(&desk, OWN);
        assert_eq!(desk.foreground.get(), Some(EDITOR));
    }

    #[test]
    fn a_window_the_user_switched_to_keeps_the_keyboard() {
        let desk = desk();
        let mut borrowed = Borrowed::default();
        assert!(borrowed.take(&desk, OWN));
        desk.foreground.set(Some(BROWSER));
        borrowed.give_back(&desk, OWN);
        assert_eq!(desk.foreground.get(), Some(BROWSER));
    }

    #[test]
    fn a_refusal_by_windows_changes_nothing() {
        let desk = desk();
        desk.keyboard_allowed.set(false);
        let mut borrowed = Borrowed::default();
        assert!(!borrowed.take(&desk, OWN));
        assert!(!borrowed.held());
        borrowed.give_back(&desk, OWN);
        assert_eq!(desk.foreground.get(), Some(EDITOR));
    }

    #[test]
    fn a_keyboard_that_went_elsewhere_is_not_fetched_back() {
        let desk = desk();
        let mut borrowed = Borrowed::default();
        assert!(borrowed.take(&desk, OWN));
        desk.foreground.set(Some(BROWSER));
        borrowed.lost();
        assert!(!borrowed.held());
        // Even when the panel is in front again later, by a new request.
        desk.foreground.set(Some(OWN));
        borrowed.give_back(&desk, OWN);
        assert_eq!(desk.foreground.get(), Some(OWN));
    }

    #[test]
    fn giving_back_without_taking_does_nothing() {
        let desk = desk();
        let mut borrowed = Borrowed::default();
        borrowed.give_back(&desk, OWN);
        assert_eq!(desk.foreground.get(), Some(EDITOR));
    }

    #[test]
    fn with_no_window_to_return_to_the_panel_just_lets_go() {
        let desk = desk();
        desk.foreground.set(None);
        let mut borrowed = Borrowed::default();
        assert!(borrowed.take(&desk, OWN));
        borrowed.give_back(&desk, OWN);
        assert_eq!(desk.foreground.get(), Some(OWN));
        assert!(!borrowed.held());
    }
}
