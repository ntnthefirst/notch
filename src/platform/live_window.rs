//! The window of another program, live, in a small window of this app.
//!
//! The window manager draws it, as a thumbnail that it keeps up to date
//! by itself. No picture of the other window reaches this process.

use std::rc::Rc;

use windows::Win32::Foundation::{BOOL, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE,
    DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWMWINDOWATTRIBUTE, DwmRegisterThumbnail,
    DwmSetWindowAttribute, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::core::Result;

use super::px::PxRect;
use super::window::{self, Class, Handler, Message, Window, WindowId, reply};

/// The class of the window the picture is in.
const CLASS: &str = "NotchLiveView";

/// The picture is looked at and never touched: whatever the pointer does
/// on it is for the window of this thread that lies below.
struct Untouched;

impl Handler for Untouched {
    fn message(&self, _: WindowId, message: Message) -> Option<isize> {
        match message {
            Message::HitTest(_) => Some(reply::NOTHING_HERE),
            Message::MouseActivate => Some(reply::DO_NOT_ACTIVATE),
            _ => None,
        }
    }
}

/// A thumbnail and the window it is in. Both go on drop.
pub struct LiveWindow {
    thumbnail: isize,
    // Declared last: the thumbnail is let go of while its window exists.
    window: Window,
}

impl LiveWindow {
    /// Prepares a picture of `source` in a hidden window directly above
    /// `panel`, which belongs to this thread.
    pub fn open(panel: WindowId, source: WindowId) -> Result<Self> {
        let window = Window::above(Class::register(CLASS)?, panel, Rc::new(Untouched))?;
        // Windows 10 knows neither of these; the corners are square there.
        let _ = set_attribute(window.id(), DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0);
        let _ = set_attribute(window.id(), DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE as i32);
        // SAFETY: the call checks both windows; the first is ours and was
        // just made.
        let thumbnail = unsafe { DwmRegisterThumbnail(window.id().hwnd(), source.hwnd()) }?;
        Ok(Self { thumbnail, window })
    }

    /// Shows `part` of what the program draws in its window at `at` on
    /// the desktop, without becoming the active window.
    pub fn show(&self, part: PxRect, at: PxRect) -> Result<()> {
        let properties = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION
                | DWM_TNP_RECTSOURCE
                | DWM_TNP_VISIBLE
                | DWM_TNP_SOURCECLIENTAREAONLY,
            // All of our window, in its own pixels.
            rcDestination: rect(PxRect::new(0, 0, at.width(), at.height())),
            rcSource: rect(part),
            opacity: u8::MAX,
            fVisible: BOOL::from(true),
            fSourceClientAreaOnly: BOOL::from(true),
        };
        window::place_on_top(self.window.id(), at)?;
        // SAFETY: the thumbnail is registered until this value is dropped,
        // and the properties outlive the call.
        unsafe { DwmUpdateThumbnailProperties(self.thumbnail, &properties) }?;
        window::show_without_activating(self.window.id());
        Ok(())
    }

    pub fn hide(&self) {
        window::hide(self.window.id());
    }
}

impl Drop for LiveWindow {
    fn drop(&mut self) {
        // SAFETY: the thumbnail was registered by this value and is let go
        // of once. When the source is gone the call fails and does nothing.
        let _ = unsafe { DwmUnregisterThumbnail(self.thumbnail) };
    }
}

const fn rect(from: PxRect) -> RECT {
    RECT {
        left: from.left,
        top: from.top,
        right: from.right,
        bottom: from.bottom,
    }
}

fn set_attribute(window: WindowId, attribute: DWMWINDOWATTRIBUTE, value: i32) -> Result<()> {
    // SAFETY: the call reads a number of the size that is given, from a
    // local that outlives it, and checks the window itself.
    unsafe {
        DwmSetWindowAttribute(
            window.hwnd(),
            attribute,
            std::ptr::from_ref(&value).cast(),
            size_of::<i32>() as u32,
        )
    }
}
