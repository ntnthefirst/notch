//! Registers a window with the shell as an app bar, for the notices the
//! shell sends to those: among them that a full-screen app came or went.
//!
//! The registration claims no room on screen. That takes a second request
//! to the shell, which is never made here.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{ABM_NEW, ABM_REMOVE, APPBARDATA, SHAppBarMessage};

/// A registration with the shell. Dropping it ends it.
pub struct AppBar(HWND);

impl AppBar {
    /// Asks the shell to send its notices to `window` as `message`.
    /// `None` when the shell refuses or there is no shell.
    pub fn register(window: HWND, message: u32) -> Option<Self> {
        let mut data = describe(window);
        data.uCallbackMessage = message;
        // SAFETY: `data` states its own size and outlives the call.
        let accepted = unsafe { SHAppBarMessage(ABM_NEW, &mut data) } != 0;
        accepted.then_some(Self(window))
    }
}

impl Drop for AppBar {
    fn drop(&mut self) {
        let mut data = describe(self.0);
        // SAFETY: `data` states its own size and outlives the call. A
        // shell that forgot the registration ignores the request.
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
    }
}

fn describe(window: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        ..Default::default()
    }
}
