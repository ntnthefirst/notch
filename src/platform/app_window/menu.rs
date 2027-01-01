//! The menu of the window: what Windows shows at a right click on a title
//! bar. It has to be asked for, as the app draws the title bar.

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnableMenuItem, GetSystemMenu, IsZoomed, MENU_ITEM_FLAGS, MF_BYCOMMAND, MF_ENABLED, MF_GRAYED,
    PostMessageW, SC_CLOSE, SC_KEYMENU, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE,
    SendMessageW, SetMenuDefaultItem, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
    WM_SYSCOMMAND,
};

use crate::platform::px::PxPoint;
use crate::platform::window::WindowId;

/// The low bits of a command are Windows' own.
const COMMAND_BITS: usize = 0xFFF0;
/// The key that opens the menu of a window, together with Alt.
const SPACE: isize = b' ' as isize;

/// What the buttons of the title bar ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Minimize,
    Maximize,
    Restore,
}

/// Has Windows carry out a command as if it came from its own title bar,
/// with the movement that belongs to it.
pub fn command(window: WindowId, command: Command) {
    let number = match command {
        Command::Minimize => SC_MINIMIZE,
        Command::Maximize => SC_MAXIMIZE,
        Command::Restore => SC_RESTORE,
    };
    // SAFETY: the message carries plain numbers, and the call checks the
    // window itself.
    unsafe {
        SendMessageW(
            window.hwnd(),
            WM_SYSCOMMAND,
            WPARAM(number as usize),
            LPARAM(0),
        )
    };
}

/// Whether this command would put the keyboard in a menu bar. The window
/// has none, and without this Alt or F10 by itself would leave it deaf
/// until the next key. Alt and the space bar open the menu of the window.
pub(super) const fn is_for_a_menu_bar(wparam: usize, lparam: isize) -> bool {
    wparam & COMMAND_BITS == SC_KEYMENU as usize && lparam != SPACE
}

/// What can be chosen, in a window that is maximised or not.
const fn states(maximized: bool) -> [(u32, bool); 6] {
    [
        (SC_RESTORE, maximized),
        (SC_MOVE, !maximized),
        (SC_SIZE, !maximized),
        (SC_MINIMIZE, true),
        (SC_MAXIMIZE, !maximized),
        (SC_CLOSE, true),
    ]
}

/// Shows the menu of the window with a corner at this pixel of the desktop,
/// until something is chosen or it is put away.
pub(super) fn show(window: WindowId, at: PxPoint) {
    let hwnd = window.hwnd();
    // SAFETY: the calls check the window themselves. The menu belongs to
    // the window and lives as long as it does. Nothing but plain numbers
    // is passed on.
    unsafe {
        let menu = GetSystemMenu(hwnd, false);
        if menu.is_invalid() {
            return;
        }
        for (item, enabled) in states(IsZoomed(hwnd).as_bool()) {
            let state: MENU_ITEM_FLAGS = if enabled { MF_ENABLED } else { MF_GRAYED };
            let _ = EnableMenuItem(menu, item, MF_BYCOMMAND | state);
        }
        let _ = SetMenuDefaultItem(menu, SC_CLOSE, 0);
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, at.x, at.y, 0, hwnd, None);
        if chosen.0 != 0 {
            let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(chosen.0 as usize), LPARAM(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_maximised_window_can_be_restored_and_not_moved() {
        let can = |maximized, wanted| {
            states(maximized)
                .iter()
                .any(|&(item, enabled)| item == wanted && enabled)
        };
        assert!(can(true, SC_RESTORE) && !can(true, SC_MOVE) && !can(true, SC_MAXIMIZE));
        assert!(!can(false, SC_RESTORE) && can(false, SC_MOVE) && can(false, SC_SIZE));
        assert!(can(true, SC_CLOSE) && can(false, SC_MINIMIZE));
    }

    #[test]
    fn alt_by_itself_goes_nowhere_and_alt_space_opens_the_menu() {
        let keymenu = SC_KEYMENU as usize;
        assert!(is_for_a_menu_bar(keymenu, 0));
        assert!(is_for_a_menu_bar(keymenu | 2, b'x' as isize));
        assert!(!is_for_a_menu_bar(keymenu, SPACE));
        assert!(!is_for_a_menu_bar(SC_CLOSE as usize, 0));
    }
}
