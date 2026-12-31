//! The real clipboard: the one of Windows, which every program and every
//! desktop of the PC shares.

use super::{
    Backing, Form, PasteError, PasteTarget, Picture, Port, ReadError, ReadLimits, Session,
    Subscription, Undeveloped,
};
use crate::platform::service_window::Handle;
use crate::platform::{clipboard, picture};

/// Reads and replaces what is on the clipboard of Windows, and pastes
/// into the window the user works in. Making this value does nothing;
/// only its methods reach the clipboard.
///
/// It belongs to the thread of the service window.
pub struct SystemClipboard {
    window: Handle,
}

impl SystemClipboard {
    /// `window` is the service window. Once the port is subscribed,
    /// Windows reports every change of the clipboard to it, and it is
    /// named as the owner of what the app puts on the clipboard.
    pub fn new(window: Handle) -> Self {
        Self { window }
    }
}

impl Port for SystemClipboard {
    fn backing(&self) -> Backing {
        Backing::System
    }

    fn another(&self) -> Box<dyn Port> {
        Box::new(Self {
            window: self.window,
        })
    }

    fn subscribe(&mut self) -> Result<Box<dyn Subscription>, ReadError> {
        Ok(Box::new(clipboard::listen(self.window.raw())?))
    }

    fn sequence(&self) -> u32 {
        clipboard::sequence()
    }

    fn open(&mut self) -> Result<Box<dyn Session + '_>, ReadError> {
        Ok(Box::new(clipboard::open(self.window.raw())?))
    }

    fn develop(&mut self, picture: Undeveloped, limits: &ReadLimits) -> Result<Picture, ReadError> {
        picture::develop(picture, limits)
    }

    fn write(&mut self, forms: &[Form<'_>]) -> Result<(), PasteError> {
        clipboard::write(self.window.raw(), forms)
    }

    fn focused(&self) -> Option<PasteTarget> {
        clipboard::focused()
    }

    fn paste(&mut self, target: PasteTarget) -> Result<(), PasteError> {
        clipboard::paste(target)
    }
}
