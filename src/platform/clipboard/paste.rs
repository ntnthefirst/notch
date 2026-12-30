//! Pasting into the window the user was working in.
//!
//! This is the one place where the app presses keys for the user. It does
//! so only when asked to through the port, which happens only in answer
//! to a click or key press on an item. Which keys is decided in
//! [`crate::clipboard::keys`].

use std::ffi::c_void;
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_LCONTROL, VK_LMENU,
    VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::calls::WindowId;
use crate::clipboard::keys::{self, Key, Modifier, Stroke};
use crate::clipboard::port::{PasteError, PasteTarget, retry};
use crate::platform::{window_facts, windows_list};
use crate::theme::clipboard::{PASTE_FOCUS_ATTEMPTS, PASTE_FOCUS_WAIT_MS};

fn foreground() -> HWND {
    // SAFETY: the call has no preconditions.
    unsafe { GetForegroundWindow() }
}

fn is_own(window: HWND) -> bool {
    window_facts::process_of(window) == Some(std::process::id())
}

/// The window the user is working in, unless it is one of the app's own.
pub fn focused() -> Option<PasteTarget> {
    let window = foreground();
    (!window.is_invalid() && !is_own(window)).then_some(PasteTarget(window.0 as isize))
}

const fn virtual_key(modifier: Modifier) -> VIRTUAL_KEY {
    match modifier {
        Modifier::LeftControl => VK_LCONTROL,
        Modifier::RightControl => VK_RCONTROL,
        Modifier::LeftShift => VK_LSHIFT,
        Modifier::RightShift => VK_RSHIFT,
        Modifier::LeftAlt => VK_LMENU,
        Modifier::RightAlt => VK_RMENU,
        Modifier::LeftWin => VK_LWIN,
        Modifier::RightWin => VK_RWIN,
    }
}

/// The modifiers that are down at this moment.
fn held() -> Vec<Modifier> {
    let is_down = |modifier: &Modifier| {
        // SAFETY: the call has no preconditions.
        let state = unsafe { GetAsyncKeyState(i32::from(virtual_key(*modifier).0)) };
        // The highest bit says the key is down, which makes it negative.
        state < 0
    };
    Modifier::ALL.into_iter().filter(is_down).collect()
}

fn input(stroke: &Stroke) -> INPUT {
    let (key, extended) = match stroke.key {
        Key::V => (VK_V, false),
        Key::Modifier(modifier) => (virtual_key(modifier), modifier.is_extended()),
    };
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if !stroke.down {
        flags |= KEYEVENTF_KEYUP;
    }
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Sends strokes to whichever window has the keyboard. Returns how many
/// of them Windows took.
fn send(strokes: &[Stroke]) -> usize {
    let inputs: Vec<INPUT> = strokes.iter().map(input).collect();
    if inputs.is_empty() {
        return 0;
    }
    // SAFETY: `inputs` is a slice of fully initialised keyboard inputs
    // and the size given is that of one of them.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    sent as usize
}

/// Gives the keyboard back to `target` and presses the keys that paste.
pub fn paste(target: PasteTarget) -> Result<(), PasteError> {
    let window = HWND(target.0 as *mut c_void);
    if window.is_invalid() || is_own(window) {
        return Err(PasteError::NotPasted);
    }
    if foreground() != window {
        // Fails for a window that is gone, and when Windows does not let
        // this app decide which window is in front.
        if windows_list::bring_to_front(WindowId(target.0)).is_err() {
            return Err(PasteError::NotPasted);
        }
        // Coming to the front takes the other program a moment.
        let wait = || thread::sleep(Duration::from_millis(u64::from(PASTE_FOCUS_WAIT_MS)));
        let in_front = || (foreground() == window).then_some(());
        retry(PASTE_FOCUS_ATTEMPTS, wait, in_front).ok_or(PasteError::NotPasted)?;
    }
    let strokes = keys::paste_chord(&held());
    // The keys go to whichever window is in front. That must be the one
    // that was asked for, or they are not sent at all.
    if foreground() != window {
        return Err(PasteError::NotPasted);
    }
    if send(&strokes) == strokes.len() {
        return Ok(());
    }
    // Windows took none or only some. A key that went down and did not
    // come up would stay stuck, so every key this app pressed is let go.
    send(&keys::let_go(&strokes));
    Err(PasteError::NotPasted)
}
