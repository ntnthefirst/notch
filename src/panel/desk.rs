//! What the panel needs to know about the desktop around it, and the one
//! thing it does to it. Behind a trait, so tests can describe a desktop
//! with any monitors and any cursor without touching the real one.

use crate::platform::display::{self, Monitor};
use crate::platform::keys::{self, Held};
use crate::platform::px::PxPoint;
use crate::platform::window::WindowId;
use crate::platform::{focus, look_facts, window_facts};

/// The desktop as the panel sees it.
pub trait Desk {
    /// The monitor the panel lives on, if there is one right now.
    fn monitor(&self) -> Option<Monitor>;
    /// Where the cursor is, if Windows will say.
    fn cursor(&self) -> Option<PxPoint>;
    /// Whether the main button of the mouse is held down.
    fn primary_down(&self) -> bool;
    /// What was held down on the keyboard when the message that is being
    /// handled came about.
    fn held(&self) -> Held;
    /// Whether the user lets Windows animate.
    fn animations(&self) -> bool;
    /// Whether the user has apps look light.
    fn light_apps(&self) -> bool;
    /// The window that has the keyboard.
    fn foreground(&self) -> Option<WindowId>;
    /// Gives the keyboard to `window`. Returns whether Windows allowed it.
    fn give_keyboard_to(&self, window: WindowId) -> bool;
}

/// The real desktop.
#[derive(Debug, Default)]
pub struct SystemDesk;

impl Desk for SystemDesk {
    fn monitor(&self) -> Option<Monitor> {
        display::primary_monitor()
    }

    fn cursor(&self) -> Option<PxPoint> {
        display::cursor()
    }

    fn primary_down(&self) -> bool {
        display::primary_button_down()
    }

    fn held(&self) -> Held {
        keys::held()
    }

    fn animations(&self) -> bool {
        display::animations_enabled()
    }

    fn light_apps(&self) -> bool {
        look_facts::light_apps()
    }

    fn foreground(&self) -> Option<WindowId> {
        window_facts::foreground().map(|front| WindowId::from_raw(front.id))
    }

    fn give_keyboard_to(&self, window: WindowId) -> bool {
        focus::give_to(window)
    }
}

/// A desktop that is whatever a test says it is. Nothing here reaches
/// Windows, so the keyboard of the real desktop stays where it is.
#[cfg(any(test, feature = "dev"))]
#[derive(Debug)]
pub struct ScriptedDesk {
    pub monitor: std::cell::Cell<Option<Monitor>>,
    pub cursor: std::cell::Cell<Option<PxPoint>>,
    pub primary_down: std::cell::Cell<bool>,
    pub held: std::cell::Cell<Held>,
    pub animations: std::cell::Cell<bool>,
    pub light_apps: std::cell::Cell<bool>,
    pub foreground: std::cell::Cell<Option<WindowId>>,
    /// Whether asking for the keyboard works, as it does right after input.
    pub keyboard_allowed: std::cell::Cell<bool>,
}

#[cfg(any(test, feature = "dev"))]
impl ScriptedDesk {
    /// A desktop with this monitor, the cursor nowhere, no button held,
    /// animations on and no window holding the keyboard.
    pub fn with(monitor: Monitor) -> Self {
        use std::cell::Cell;
        Self {
            monitor: Cell::new(Some(monitor)),
            cursor: Cell::new(None),
            primary_down: Cell::new(false),
            held: Cell::new(Held::default()),
            animations: Cell::new(true),
            light_apps: Cell::new(false),
            foreground: Cell::new(None),
            keyboard_allowed: Cell::new(true),
        }
    }
}

#[cfg(any(test, feature = "dev"))]
impl Desk for ScriptedDesk {
    fn monitor(&self) -> Option<Monitor> {
        self.monitor.get()
    }

    fn cursor(&self) -> Option<PxPoint> {
        self.cursor.get()
    }

    fn primary_down(&self) -> bool {
        self.primary_down.get()
    }

    fn held(&self) -> Held {
        self.held.get()
    }

    fn animations(&self) -> bool {
        self.animations.get()
    }

    fn light_apps(&self) -> bool {
        self.light_apps.get()
    }

    fn foreground(&self) -> Option<WindowId> {
        self.foreground.get()
    }

    fn give_keyboard_to(&self, window: WindowId) -> bool {
        let allowed = self.keyboard_allowed.get();
        if allowed {
            self.foreground.set(Some(window));
        }
        allowed
    }
}
