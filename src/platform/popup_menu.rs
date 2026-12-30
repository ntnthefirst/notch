//! A menu that pops up at a place on screen, such as the one of the tray
//! icon.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetSystemMetrics, HMENU, MF_SEPARATOR, MF_STRING,
    PostMessageW, SM_MENUDROPALIGNMENT, SetForegroundWindow, SetMenuDefaultItem, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TrackPopupMenuEx,
    WM_NULL,
};
use windows::core::{HSTRING, PCWSTR, Result};

/// One line of a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line<'a> {
    /// A choice. `number` comes back when it is picked and must not be 0.
    Item {
        number: u32,
        label: &'a str,
    },
    Separator,
}

/// Shows the menu at a position on screen and waits until the user picks
/// a line or dismisses the menu. Gives the number of the line picked.
///
/// `owner` becomes the foreground window while the menu is up: Windows
/// only closes a menu on a click elsewhere when its owner is in front.
/// `default` is the number of the line shown as the main choice.
pub fn choose(owner: HWND, lines: &[Line<'_>], default: u32, x: i32, y: i32) -> Option<u32> {
    let menu = Menu::build(lines, default).ok()?;
    // SAFETY: the call takes a plain value. When Windows refuses, the
    // menu still works and only stays open until a line is picked.
    let _ = unsafe { SetForegroundWindow(owner) };
    // SAFETY: the call takes a plain value and has no preconditions.
    let opens_leftwards = unsafe { GetSystemMetrics(SM_MENUDROPALIGNMENT) } != 0;
    let side = if opens_leftwards {
        TPM_RIGHTALIGN
    } else {
        TPM_LEFTALIGN
    };
    // The choice comes back as the result instead of as a message to the
    // owner. The notification area is at the bottom of most screens, so
    // the menu opens upwards; Windows moves it where it would not fit.
    let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | side;
    // SAFETY: the menu is alive until `menu` is dropped, after the call,
    // and the owner is a window of this thread.
    let picked = unsafe { TrackPopupMenuEx(menu.0, flags.0, x, y, owner, None) };
    // Windows asks for a message to the owner after the menu, so that the
    // next click on the icon opens it again.
    // SAFETY: the call takes plain values; a failure loses nothing.
    let _ = unsafe { PostMessageW(owner, WM_NULL, WPARAM(0), LPARAM(0)) };
    u32::try_from(picked.0).ok().filter(|number| *number != 0)
}

/// A menu that is destroyed again on drop.
struct Menu(HMENU);

impl Menu {
    fn build(lines: &[Line<'_>], default: u32) -> Result<Self> {
        // SAFETY: the call has no preconditions.
        let menu = Self(unsafe { CreatePopupMenu() }?);
        for line in lines {
            match *line {
                Line::Item { number, label } => {
                    let label = HSTRING::from(label);
                    // SAFETY: the menu is alive and the label is a
                    // null-terminated string that the call copies.
                    unsafe { AppendMenuW(menu.0, MF_STRING, number as usize, &label) }?;
                }
                // SAFETY: the menu is alive; a separator has no label.
                Line::Separator => unsafe { AppendMenuW(menu.0, MF_SEPARATOR, 0, PCWSTR::null()) }?,
            }
        }
        // SAFETY: the menu is alive. A zero says `default` is the number
        // of a line, not its position. Only the look of that line depends
        // on this, so a failure is no reason to show no menu.
        let _ = unsafe { SetMenuDefaultItem(menu.0, default, 0) };
        Ok(menu)
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        // SAFETY: the menu was created by this value, is no longer on
        // screen, and is destroyed only here.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{
        GET_MENU_DEFAULT_ITEM_FLAGS, GetMenuDefaultItem, GetMenuItemCount, GetMenuItemID,
    };

    use super::*;

    const LINES: [Line<'_>; 4] = [
        Line::Item {
            number: 1,
            label: "Openen",
        },
        Line::Item {
            number: 2,
            label: "Verbergen",
        },
        Line::Separator,
        Line::Item {
            number: 4,
            label: "Afsluiten",
        },
    ];

    // A menu that is built and never shown puts nothing on screen.
    #[test]
    fn a_menu_holds_its_lines_in_order_with_their_numbers() {
        let menu = Menu::build(&LINES, 1).unwrap();
        // SAFETY: the menu is alive, and the calls only read from it.
        unsafe {
            assert_eq!(GetMenuItemCount(menu.0), 4);
            assert_eq!(GetMenuItemID(menu.0, 0), 1);
            assert_eq!(GetMenuItemID(menu.0, 1), 2);
            assert_eq!(GetMenuItemID(menu.0, 3), 4);
        }
    }

    #[test]
    fn the_default_line_is_marked() {
        let menu = Menu::build(&LINES, 2).unwrap();
        // SAFETY: the menu is alive, and the call only reads from it.
        let default = unsafe { GetMenuDefaultItem(menu.0, 0, GET_MENU_DEFAULT_ITEM_FLAGS(0)) };
        assert_eq!(default, 2);
    }
}
