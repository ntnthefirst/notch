//! What a window asks of the pointer.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};

use super::WindowId;

/// Sends every pointer message to this window, wherever the pointer goes,
/// until [`release_pointer`] or until Windows takes the capture away.
pub fn capture_pointer(window: WindowId) {
    // SAFETY: the call checks the window itself.
    unsafe { SetCapture(window.hwnd()) };
}

pub fn release_pointer() {
    // SAFETY: the call has no preconditions; without a capture it does
    // nothing.
    let _ = unsafe { ReleaseCapture() };
}

/// Asks for one [`PointerLeft`](super::Message::PointerLeft), when the pointer next leaves the
/// window. When it is not over the window at all, that is right away.
pub fn tell_when_pointer_leaves(window: WindowId) {
    let mut request = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: window.hwnd(),
        dwHoverTime: 0,
    };
    // SAFETY: the request outlives the call, which checks the window
    // itself.
    let _ = unsafe { TrackMouseEvent(&mut request) };
}
