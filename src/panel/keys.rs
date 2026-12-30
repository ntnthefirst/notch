//! What the keyboard sends, as the pages know it: keys by what they do,
//! and characters put together from the units Windows sends them in.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_0, VK_1, VK_9, VK_A, VK_BACK, VK_C, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE,
    VK_HOME, VK_LEFT, VK_NUMPAD1, VK_NUMPAD9, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP, VK_V,
    VK_X, VK_Y, VK_Z,
};

use crate::platform::keys::Held;
use crate::ui::{Key, Stroke};

/// The key with this virtual-key code. Nothing for a key the pages have
/// no use for.
pub(super) fn key(code: u16, held: Held) -> Option<Key> {
    let digit = |from: VIRTUAL_KEY| {
        // Counted from the key of the 1, so it is a digit from 1 to 9.
        u8::try_from(code - from.0 + 1).ok().map(Key::Digit)
    };
    Some(match VIRTUAL_KEY(code) {
        VK_TAB if held.shift => Key::BackTab,
        VK_TAB => Key::Tab,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_RETURN => Key::Enter,
        VK_SPACE => Key::Space,
        VK_ESCAPE => Key::Escape,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        VK_A => Key::A,
        VK_C => Key::C,
        VK_V => Key::V,
        VK_X => Key::X,
        VK_Y => Key::Y,
        VK_Z => Key::Z,
        VK_0 => return None,
        // Whatever the layout prints on them: on a Belgian keyboard the
        // digits need Shift, and the keys are the same.
        _ if (VK_1.0..=VK_9.0).contains(&code) => return digit(VK_1),
        _ if (VK_NUMPAD1.0..=VK_NUMPAD9.0).contains(&code) => return digit(VK_NUMPAD1),
        _ => return None,
    })
}

pub(super) fn stroke(code: u16, held: Held) -> Option<Stroke> {
    Some(Stroke {
        key: key(code, held)?,
        shift: held.shift,
        ctrl: held.ctrl,
    })
}

/// Puts characters together. Those beyond the first 65536, such as emoji,
/// come in two halves.
#[derive(Debug, Default)]
pub(super) struct Units {
    first: Option<u16>,
}

impl Units {
    /// Takes the next unit; returns the character it completes.
    pub(super) fn take(&mut self, unit: u16) -> Option<char> {
        let first = self.first.take();
        if (0xD800..0xDC00).contains(&unit) {
            self.first = Some(unit);
            return None;
        }
        let units = first.into_iter().chain([unit]);
        char::decode_utf16(units).filter_map(Result::ok).last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREE: Held = Held {
        shift: false,
        ctrl: false,
    };

    #[test]
    fn digits_come_from_the_row_and_from_the_pad() {
        for (code, digit) in [(0x31, 1), (0x39, 9), (0x61, 1), (0x69, 9)] {
            assert_eq!(key(code, FREE), Some(Key::Digit(digit)));
        }
        assert_eq!(key(0x30, FREE), None);
        assert_eq!(key(0x60, FREE), None);
    }

    #[test]
    fn shift_turns_tab_around_and_goes_along_with_the_rest() {
        let held = Held {
            shift: true,
            ctrl: true,
        };
        assert_eq!(key(VK_TAB.0, FREE), Some(Key::Tab));
        assert_eq!(key(VK_TAB.0, held), Some(Key::BackTab));
        let stroke = stroke(VK_LEFT.0, held).unwrap();
        assert_eq!(stroke.key, Key::Left);
        assert!(stroke.shift && stroke.ctrl);
    }

    #[test]
    fn keys_without_a_use_are_none() {
        // The key of the menu, F5, and the Q.
        for code in [0x5D, 0x74, 0x51] {
            assert_eq!(key(code, FREE), None);
        }
    }

    #[test]
    fn a_character_in_two_halves_comes_out_whole() {
        let mut units = Units::default();
        assert_eq!(units.take(0x41), Some('A'));
        assert_eq!(units.take(0xD83D), None);
        assert_eq!(units.take(0xDE00), Some('\u{1F600}'));
        // Half a character by itself is none.
        assert_eq!(units.take(0xDE00), None);
        assert_eq!(units.take(0xD83D), None);
        assert_eq!(units.take(0x42), Some('B'));
    }
}
