//! What is held down on the keyboard.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
};

/// The keys that change what another key or a click means.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    /// Ctrl by itself. Ctrl and Alt together are AltGr, which types.
    pub ctrl: bool,
}

/// What was held down when the message this thread is handling came about.
pub fn held() -> Held {
    let ctrl = is_down(VK_CONTROL);
    Held {
        shift: is_down(VK_SHIFT),
        ctrl: ctrl && !is_down(VK_MENU),
    }
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: the call takes a plain value and has no preconditions. The
    // highest bit is set while the key is down, which makes it negative.
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_that_got_no_keys_holds_none() {
        assert_eq!(held(), Held::default());
    }
}
