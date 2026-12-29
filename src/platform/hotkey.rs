//! Registering a key combination that Windows reports to a window wherever
//! the keyboard focus is.

use windows::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, HWND};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};
use windows::core::Error;

use crate::settings::shortcut::{Modifiers, Shortcut};

/// The error code of Windows for a combination that another program, or
/// this one, has registered already.
pub const ALREADY_REGISTERED: u32 = ERROR_HOTKEY_ALREADY_REGISTERED.0;

/// The part of an error value from Windows that holds the plain error
/// code.
const CODE_MASK: u32 = 0xFFFF;

/// Asks Windows to send `WM_HOTKEY` with `id` to `window` whenever the
/// shortcut is pressed. Call it on the thread that owns the window. An
/// error holds the Windows error code.
pub fn register(window: HWND, id: i32, shortcut: Shortcut) -> Result<(), u32> {
    let key = u32::from(shortcut.key().virtual_key());
    // SAFETY: the call takes plain values. A window that is gone, or that
    // belongs to another thread, makes it fail.
    unsafe { RegisterHotKey(window, id, flags(shortcut.modifiers()), key) }
        .map_err(|error| code_of(&error))
}

/// Gives the shortcut registered under `id` back. Fine when there is none.
pub fn unregister(window: HWND, id: i32) {
    // SAFETY: the call takes plain values. It only fails when nothing is
    // registered under this id, which is the state asked for.
    let _ = unsafe { UnregisterHotKey(window, id) };
}

/// The keys held down, as Windows wants them. Holding the combination
/// down counts as one press, not as a stream of them that would flip the
/// panel back and forth.
fn flags(held: Modifiers) -> HOT_KEY_MODIFIERS {
    let parts = [
        (held.ctrl, MOD_CONTROL),
        (held.alt, MOD_ALT),
        (held.shift, MOD_SHIFT),
        (held.win, MOD_WIN),
    ];
    parts
        .into_iter()
        .filter(|(down, _)| *down)
        .fold(MOD_NOREPEAT, |all, (_, flag)| all | flag)
}

fn code_of(error: &Error) -> u32 {
    // The error wraps the code: the low half is the code itself.
    error.code().0 as u32 & CODE_MASK
}

#[cfg(test)]
mod tests {
    use windows::core::HRESULT;

    use super::*;

    fn flags_of(shortcut: &str) -> u32 {
        flags(Shortcut::parse(shortcut).unwrap().modifiers()).0
    }

    #[test]
    fn each_held_key_becomes_its_flag() {
        let once = MOD_NOREPEAT.0;
        assert_eq!(flags_of("Ctrl+Alt+N"), once | MOD_CONTROL.0 | MOD_ALT.0);
        assert_eq!(flags_of("Win+Shift+F5"), once | MOD_WIN.0 | MOD_SHIFT.0);
        assert_eq!(flags_of("Alt+Space"), once | MOD_ALT.0);
        assert_eq!(
            flags_of("Ctrl+Alt+Shift+Win+A"),
            once | MOD_CONTROL.0 | MOD_ALT.0 | MOD_SHIFT.0 | MOD_WIN.0
        );
    }

    #[test]
    fn the_plain_code_is_taken_out_of_a_windows_error() {
        let taken = Error::from_hresult(HRESULT::from_win32(ALREADY_REGISTERED));
        assert_eq!(code_of(&taken), 1409);
    }
}
