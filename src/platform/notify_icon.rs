//! The app's icon in the notification area of the taskbar.
//!
//! The shell reports what happens to the icon by sending the window a
//! message of the app's choosing. This module asks for the current form of
//! that message, in which a click arrives with its position on screen.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NOTIFY_ICON_MESSAGE, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONDATAW_0,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::HICON;

/// The app has one icon; this tells it apart from others of one window.
const ICON_ID: u32 = 1;

/// Room for the tooltip, with its closing null.
const TIP_CAPACITY: usize = 128;

/// The dots per inch at which the taskbar draws its icons: those of the
/// main display.
pub fn dpi() -> u32 {
    // SAFETY: the call has no preconditions and cannot fail.
    unsafe { GetDpiForSystem() }
}

/// Puts the icon in the notification area and asks the shell to report on
/// it with `message`. `false` when the shell did not take it, as happens
/// while there is no taskbar.
pub fn add(window: HWND, message: u32, icon: HICON, tooltip: &str) -> bool {
    let data = describe(window, message, icon, tooltip);
    // After a restart of Explorer the icon may have survived; then adding
    // fails and changing it is what is needed.
    if !(send(NIM_ADD, &data) || send(NIM_MODIFY, &data)) {
        return false;
    }
    // Without this the shell reports in the old form, without positions.
    send(NIM_SETVERSION, &data)
}

/// Changes the picture and the tooltip of the icon. `false` when the icon
/// is not there.
pub fn modify(window: HWND, message: u32, icon: HICON, tooltip: &str) -> bool {
    send(NIM_MODIFY, &describe(window, message, icon, tooltip))
}

/// Takes the icon out of the notification area. Fine when it is not there.
pub fn remove(window: HWND) {
    let data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: ICON_ID,
        ..Default::default()
    };
    send(NIM_DELETE, &data);
}

fn send(action: NOTIFY_ICON_MESSAGE, data: &NOTIFYICONDATAW) -> bool {
    // SAFETY: `data` is a fully initialised structure of the size it
    // states, and it outlives the call.
    unsafe { Shell_NotifyIconW(action, data) }.as_bool()
}

fn describe(window: HWND, message: u32, icon: HICON, tooltip: &str) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: ICON_ID,
        // In the current form the shell only shows the tooltip when asked.
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: message,
        hIcon: icon,
        szTip: tip(tooltip),
        Anonymous: NOTIFYICONDATAW_0 {
            uVersion: NOTIFYICON_VERSION_4,
        },
        ..Default::default()
    }
}

/// The tooltip as the shell wants it: null-terminated in a fixed space. A
/// text that is too long is cut between characters, never inside one.
fn tip(text: &str) -> [u16; TIP_CAPACITY] {
    let mut buffer = [0_u16; TIP_CAPACITY];
    let mut length = 0;
    for character in text.chars() {
        let mut units = [0_u16; 2];
        let units = character.encode_utf16(&mut units);
        if length + units.len() >= TIP_CAPACITY {
            break;
        }
        buffer[length..length + units.len()].copy_from_slice(units);
        length += units.len();
    }
    buffer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(buffer: &[u16]) -> String {
        let length = buffer.iter().position(|unit| *unit == 0).unwrap();
        String::from_utf16(&buffer[..length]).unwrap()
    }

    #[test]
    fn a_short_tooltip_is_kept_whole_and_closed_with_a_null() {
        let buffer = tip("Notch is verborgen");
        assert_eq!(text_of(&buffer), "Notch is verborgen");
        assert_eq!(buffer[18], 0);
    }

    #[test]
    fn a_long_tooltip_is_cut_to_fit_with_its_closing_null() {
        let buffer = tip(&"a".repeat(500));
        assert_eq!(text_of(&buffer), "a".repeat(TIP_CAPACITY - 1));
    }

    #[test]
    fn the_cut_never_splits_a_character() {
        // Each of these takes two units; an odd space is left over.
        let buffer = tip(&"\u{10400}".repeat(100));
        let text = text_of(&buffer);
        assert_eq!(text.chars().count(), (TIP_CAPACITY - 1) / 2);
        assert!(text.chars().all(|c| c == '\u{10400}'));
    }

    #[test]
    fn the_description_names_the_window_the_message_and_the_form() {
        let data = describe(HWND::default(), 0x8001, HICON::default(), "Notch");
        assert_eq!(data.cbSize as usize, size_of::<NOTIFYICONDATAW>());
        assert_eq!(data.uCallbackMessage, 0x8001);
        assert_eq!(data.uID, ICON_ID);
        assert_eq!(text_of(&data.szTip), "Notch");
        // SAFETY: the field was just written as a version.
        assert_eq!(unsafe { data.Anonymous.uVersion }, NOTIFYICON_VERSION_4);
    }
}
