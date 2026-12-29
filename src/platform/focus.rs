//! Handing the keyboard to a window.

use windows::Win32::UI::WindowsAndMessaging::{IsWindow, SetForegroundWindow};

use super::window::WindowId;

/// Gives the keyboard to `window`, as it is, without bringing a minimised
/// window back. Windows only allows this to the process that received the
/// last input, so it works right after a click or a shortcut of ours, and
/// is refused otherwise. Returns whether it worked.
pub fn give_to(window: WindowId) -> bool {
    // SAFETY: both calls check the window themselves. A window that is gone
    // is refused before anything is asked of it.
    unsafe { IsWindow(window.hwnd()).as_bool() && SetForegroundWindow(window.hwnd()).as_bool() }
}
