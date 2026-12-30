//! What the shell reports about the tray icon, decoded. Pure: no Windows
//! calls.
//!
//! The report is a message with two values, in the form Windows has used
//! since Vista. The low half of the second value says what happened. The
//! first value holds where on screen it happened: x in its low half, y in
//! the half above, both signed, as a screen left of or above the main one
//! has negative positions.

/// A click with the left button on the icon.
const SELECT: usize = 0x0400;
/// The same by keyboard: Space or Enter while the icon has the focus.
/// Enter is reported twice, so what this leads to must be safe to repeat.
const KEY_SELECT: usize = 0x0401;
/// A click with the right button, or the menu key on the keyboard.
const CONTEXT_MENU: usize = 0x007B;

const HALF_MASK: usize = 0xFFFF;
const HALF_BITS: u32 = 16;

/// A place on screen, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub x: i32,
    pub y: i32,
}

/// What the user did to the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// Picked the icon itself.
    Activate,
    /// Asked for the menu, to appear at this place.
    Menu(Anchor),
}

/// Reads a report of the shell. `None` for everything the app does not act
/// on, such as the mouse merely moving over the icon.
pub fn decode(wparam: usize, lparam: isize) -> Option<Gesture> {
    match lparam as usize & HALF_MASK {
        SELECT | KEY_SELECT => Some(Gesture::Activate),
        CONTEXT_MENU => Some(Gesture::Menu(Anchor {
            x: signed_half(wparam),
            y: signed_half(wparam >> HALF_BITS),
        })),
        _ => None,
    }
}

/// The low half of `value` as a signed number.
fn signed_half(value: usize) -> i32 {
    i32::from((value & HALF_MASK) as u16 as i16)
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Shell::{NIN_SELECT, NINF_KEY};
    use windows::Win32::UI::WindowsAndMessaging::{WM_CONTEXTMENU, WM_LBUTTONDOWN, WM_MOUSEMOVE};

    use super::*;

    const ICON_ID: isize = 1;

    /// A report as the shell sends it: the event with the icon's id above
    /// it, and the position packed into the first value.
    fn report(event: u32, x: i16, y: i16) -> (usize, isize) {
        let position = (x as u16 as usize) | ((y as u16 as usize) << 16);
        (position, event as isize | (ICON_ID << 16))
    }

    fn decoded(event: u32, x: i16, y: i16) -> Option<Gesture> {
        let (wparam, lparam) = report(event, x, y);
        decode(wparam, lparam)
    }

    #[test]
    fn the_numbers_are_those_of_windows() {
        assert_eq!(SELECT, NIN_SELECT as usize);
        assert_eq!(KEY_SELECT, (NIN_SELECT | NINF_KEY) as usize);
        assert_eq!(CONTEXT_MENU, WM_CONTEXTMENU as usize);
    }

    #[test]
    fn a_left_click_and_the_keyboard_pick_the_icon() {
        assert_eq!(decoded(NIN_SELECT, 100, 200), Some(Gesture::Activate));
        assert_eq!(
            decoded(NIN_SELECT | NINF_KEY, 100, 200),
            Some(Gesture::Activate)
        );
    }

    #[test]
    fn a_right_click_asks_for_the_menu_where_it_happened() {
        assert_eq!(
            decoded(WM_CONTEXTMENU, 1890, 1060),
            Some(Gesture::Menu(Anchor { x: 1890, y: 1060 }))
        );
    }

    #[test]
    fn positions_on_a_screen_to_the_left_or_above_are_negative() {
        assert_eq!(
            decoded(WM_CONTEXTMENU, -1200, -40),
            Some(Gesture::Menu(Anchor { x: -1200, y: -40 }))
        );
    }

    #[test]
    fn the_id_of_the_icon_does_not_change_what_happened() {
        let (wparam, lparam) = report(WM_CONTEXTMENU, 5, 6);
        let other_icon = (lparam & 0xFFFF) | (7 << 16);
        assert_eq!(decode(wparam, lparam), decode(wparam, other_icon));
    }

    #[test]
    fn everything_else_is_ignored() {
        assert_eq!(decoded(WM_MOUSEMOVE, 1, 1), None);
        assert_eq!(decoded(WM_LBUTTONDOWN, 1, 1), None);
        assert_eq!(decode(0, 0), None);
    }
}
