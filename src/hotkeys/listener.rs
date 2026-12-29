//! Ties the shortcuts to the service window, where Windows reports them.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Action, Binding, Bindings, Hotkeys};
use crate::platform::service_window::{ServiceWindow, Subscription, message};
use crate::settings::shortcuts::Shortcuts;

/// The global shortcuts of the app, live for as long as this value is.
/// Dropping it gives every shortcut back.
pub struct GlobalShortcuts {
    bindings: Rc<RefCell<Bindings>>,
    _pressed: Subscription,
}

impl GlobalShortcuts {
    /// Starts listening on the service window. `on_action` is called, on
    /// the thread of that window, each time a shortcut is pressed. Nothing
    /// is registered until [`GlobalShortcuts::apply`].
    pub fn attach(
        window: &ServiceWindow,
        port: Box<dyn Hotkeys>,
        mut on_action: impl FnMut(Action) + 'static,
    ) -> Self {
        let bindings = Rc::new(RefCell::new(Bindings::new(port)));
        let held = Rc::clone(&bindings);
        let pressed = window.subscribe(message::HOTKEY, move |values| {
            // A press that was still under way when its shortcut was given
            // back is not acted on.
            let active = |action: &Action| {
                held.try_borrow()
                    .is_ok_and(|bindings| bindings.is_active(*action))
            };
            if let Some(action) = Action::from_id(values.wparam).filter(active) {
                on_action(action);
            }
        });
        Self {
            bindings,
            _pressed: pressed,
        }
    }

    /// Registers what the settings ask for, at once, and reports on every
    /// action. Call it at start and whenever a shortcut setting changed.
    pub fn apply(&self, shortcuts: &Shortcuts) -> Vec<Binding> {
        self.bindings.borrow_mut().apply(shortcuts)
    }
}
