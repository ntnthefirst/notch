//! Window messages of an ordinary window, read into values.

use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::UI::WindowsAndMessaging::{
    WM_APP, WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE, WM_DPICHANGED, WM_ERASEBKGND, WM_GETOBJECT,
    WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NCACTIVATE, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP,
    WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_PAINT, WM_SETTINGCHANGE, WM_SIZE, WM_SYSCHAR,
    WM_SYSCOLORCHANGE, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
};

use super::part::is_button;
use crate::platform::px::{PxPoint, PxRect};

/// What the main button and the pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Moved,
    Pressed,
    Released,
}

/// What the window is wiped on, for the length of one [`Event::Erase`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ground(pub(super) HDC);

/// Something that happened to the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Paint,
    /// Windows is about to wipe the window before it is painted.
    Erase(Ground),
    /// The inside of the window has this size now, in pixels; zero while
    /// it is minimised.
    Resized {
        width: i32,
        height: i32,
    },
    /// The window came to a display with another scaling, which suggests
    /// this place and size.
    Rescaled {
        dpi: u32,
        place: PxRect,
    },
    /// At this pixel of the inside of the window.
    Pointer(Pointer, PxPoint),
    PointerLeft,
    /// On the title bar, at this pixel of the desktop. Of presses only
    /// those on its buttons: the others move the window.
    OnBar(Pointer, PxPoint),
    BarLeft,
    /// The window became the one in use, or no longer is.
    Active(bool),
    CaptureLost,
    /// A wheel turned, over this pixel of the desktop.
    Wheel {
        dx: i32,
        dy: i32,
        at: PxPoint,
    },
    /// A key, by its virtual key code. `system` is one with Alt held.
    Key {
        down: bool,
        code: u16,
        system: bool,
    },
    /// A UTF-16 code unit of typed text.
    Char {
        unit: u16,
        system: bool,
    },
    FocusLost,
    Timer(usize),
    /// A setting or a colour of Windows changed.
    SettingsChanged,
    /// A screen reader asks for the window.
    Object {
        wparam: usize,
        lparam: isize,
    },
    /// A message of the app's own, numbered from zero.
    App(u32),
    Close,
}

const LAST_APP_MESSAGE: u32 = 0xBFFF;
/// Declared with the common controls, which the app does not use.
const WM_MOUSELEAVE: u32 = 0x02A3;

fn word(value: isize) -> i32 {
    i32::from(value as u16 as i16)
}

pub(super) fn point(lparam: isize) -> PxPoint {
    PxPoint::new(word(lparam), word(lparam >> 16))
}

/// Reads a message and its parameters. `None` for what the app has no
/// say in.
///
/// # Safety
///
/// For `WM_DPICHANGED` the second parameter has to point to a rectangle,
/// as it does when Windows sends it.
pub(super) unsafe fn read(message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<Event> {
    let (wparam, lparam) = (wparam.0, lparam.0);
    let code = wparam as u16;
    let turned = word((wparam >> 16) as isize);
    let key = |down, system| Event::Key { down, code, system };
    Some(match message {
        WM_PAINT => Event::Paint,
        WM_ERASEBKGND => Event::Erase(Ground(HDC(wparam as *mut _))),
        WM_SIZE => Event::Resized {
            width: i32::from(lparam as u16),
            height: i32::from((lparam >> 16) as u16),
        },
        WM_DPICHANGED => {
            // SAFETY: the caller vouches for the pointer.
            let place = unsafe { (lparam as *const RECT).as_ref() }?;
            Event::Rescaled {
                dpi: u32::from(code),
                place: PxRect::new(place.left, place.top, place.right, place.bottom),
            }
        }
        WM_MOUSEMOVE => Event::Pointer(Pointer::Moved, point(lparam)),
        WM_LBUTTONDOWN => Event::Pointer(Pointer::Pressed, point(lparam)),
        WM_LBUTTONUP => Event::Pointer(Pointer::Released, point(lparam)),
        WM_MOUSELEAVE => Event::PointerLeft,
        WM_NCMOUSEMOVE => Event::OnBar(Pointer::Moved, point(lparam)),
        // The second press of a quick pair counts like any other.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if is_button(wparam) => {
            Event::OnBar(Pointer::Pressed, point(lparam))
        }
        WM_NCLBUTTONUP if is_button(wparam) => Event::OnBar(Pointer::Released, point(lparam)),
        WM_NCMOUSELEAVE => Event::BarLeft,
        WM_NCACTIVATE => Event::Active(wparam != 0),
        WM_CAPTURECHANGED => Event::CaptureLost,
        WM_MOUSEWHEEL => Event::Wheel {
            dx: 0,
            dy: turned,
            at: point(lparam),
        },
        WM_MOUSEHWHEEL => Event::Wheel {
            dx: turned,
            dy: 0,
            at: point(lparam),
        },
        WM_KEYDOWN => key(true, false),
        WM_KEYUP => key(false, false),
        WM_SYSKEYDOWN => key(true, true),
        WM_SYSKEYUP => key(false, true),
        WM_CHAR => Event::Char {
            unit: code,
            system: false,
        },
        WM_SYSCHAR => Event::Char {
            unit: code,
            system: true,
        },
        WM_KILLFOCUS => Event::FocusLost,
        WM_TIMER => Event::Timer(wparam),
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => Event::SettingsChanged,
        WM_GETOBJECT => Event::Object { wparam, lparam },
        WM_CLOSE => Event::Close,
        WM_APP..=LAST_APP_MESSAGE => Event::App(message - WM_APP),
        _ => return None,
    })
}
