//! What the window and the part leave for each other. The window asks from
//! its own messages, when the parts are not at hand, so it reads a copy of
//! what there is and leaves its wishes here for the part.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::app::parts::Wake;
use crate::clipboard::port::{Port, ReadLimits};
use crate::clipboard::privacy::{self, Decision};
use crate::look::Chooser;
use crate::settings_window::apply::{Handed, Outcome};
use crate::settings_window::{Delegate, Model, SettingsEffect};
use crate::theme::settings_window::PASTE_MAX_BYTES;

pub(super) struct Mailbox {
    /// What the window draws, kept up to date by the part.
    pub(super) model: RefCell<Model>,
    asked: RefCell<Vec<SettingsEffect>>,
    /// The window was closed and can be dropped.
    pub(super) closed: Cell<bool>,
    chooser: Rc<Chooser>,
    /// For a paste into a field, and nothing else.
    clipboard: RefCell<Box<dyn Port>>,
    wake: Wake,
}

impl Mailbox {
    pub(super) fn new(chooser: Rc<Chooser>, clipboard: Box<dyn Port>, wake: Wake) -> Self {
        Self {
            model: RefCell::default(),
            asked: RefCell::default(),
            closed: Cell::new(false),
            chooser,
            clipboard: RefCell::new(clipboard),
            wake,
        }
    }

    pub(super) fn take(&self) -> Vec<SettingsEffect> {
        std::mem::take(&mut *self.asked.borrow_mut())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.asked.borrow().is_empty()
    }
}

impl Delegate for Mailbox {
    fn model(&self) -> Model {
        let mut model = self.model.borrow().clone();
        // Asked here, so it is true for every frame.
        model.glass = self.chooser.obstacle();
        model
    }

    fn carry(&self, effect: SettingsEffect) -> Outcome {
        if effect == SettingsEffect::Paste {
            return Outcome {
                handed: Some(Handed::Paste),
                ..Outcome::default()
            };
        }
        if let SettingsEffect::Change(settings) = &effect {
            // Drawn as asked at once; the part puts it back when storing
            // fails.
            self.model.borrow_mut().settings = (**settings).clone();
        }
        self.asked.borrow_mut().push(effect);
        (self.wake)();
        Outcome::default()
    }

    /// Only ever called for a key the user pressed in the window. What a
    /// program marked as private is left where it is.
    fn paste(&self) -> Option<String> {
        let limits = ReadLimits {
            max_bytes: PASTE_MAX_BYTES,
            max_pixels: 0,
            max_files: 0,
        };
        let mut port = self.clipboard.try_borrow_mut().ok()?;
        let mut session = port.open().ok()?;
        let glance = session.glance().ok()?;
        let Decision::Record(permit) = privacy::decide(&glance.signals) else {
            return None;
        };
        let text = session.text(&permit, &limits).ok()?;
        Some(text.plain)
    }

    fn closed(&self) {
        self.closed.set(true);
        (self.wake)();
    }
}
