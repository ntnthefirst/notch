//! Whether the user sits at this PC or sees it from another one, and the
//! window message that says that changed.

use windows::Win32::Foundation::HWND;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_REMOTESESSION, WTS_CONSOLE_CONNECT, WTS_REMOTE_CONNECT,
    WTS_SESSION_REMOTE_CONTROL,
};
use windows::core::Result;

/// The session was taken over from another PC, as the first value of
/// [`message::SESSION_CHANGE`].
///
/// [`message::SESSION_CHANGE`]: super::service_window::message::SESSION_CHANGE
pub const REMOTE_CONNECT: usize = WTS_REMOTE_CONNECT as usize;

/// Whether this session is shown on another PC.
pub fn is_remote() -> bool {
    // SAFETY: the call has no preconditions.
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

/// Whether a session message says that the session moved to another screen.
/// `kind` is the first value of the message. Its other kinds, such as
/// locking the PC, change nothing here.
pub const fn is_change(kind: usize) -> bool {
    kind == REMOTE_CONNECT
        || kind == WTS_CONSOLE_CONNECT as usize
        || kind == WTS_SESSION_REMOTE_CONTROL as usize
}

/// While this lives, Windows tells the window about its session.
#[derive(Debug)]
pub struct Subscription(HWND);

impl Subscription {
    pub fn register(window: HWND) -> Result<Self> {
        // SAFETY: the call checks the window itself.
        unsafe { WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) }?;
        Ok(Self(window))
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        // SAFETY: undoes the registration above. It fails when the window
        // is gone, which ended the registration already.
        let _ = unsafe { WTSUnRegisterSessionNotification(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{WTS_SESSION_LOCK, WTS_SESSION_UNLOCK};

    use super::*;

    #[test]
    fn only_a_move_to_another_screen_counts() {
        assert!(is_change(REMOTE_CONNECT));
        assert!(is_change(WTS_CONSOLE_CONNECT as usize));
        assert!(!is_change(WTS_SESSION_LOCK as usize));
        assert!(!is_change(WTS_SESSION_UNLOCK as usize));
    }
}
