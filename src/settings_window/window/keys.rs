//! Virtual key codes and typed characters, as the kit knows them.

use crate::ui::{Key, Stroke};

/// The key with this virtual key code, when it is one the window acts on.
/// A letter only counts with Ctrl; without it, it arrives as text.
pub(super) fn stroke(code: u16, shift: bool, ctrl: bool) -> Option<Stroke> {
    let key = match code {
        0x08 => Key::Backspace,
        0x09 if shift => Key::BackTab,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x1B => Key::Escape,
        0x20 => Key::Space,
        0x23 => Key::End,
        0x24 => Key::Home,
        0x25 => Key::Left,
        0x26 => Key::Up,
        0x27 => Key::Right,
        0x28 => Key::Down,
        0x2E => Key::Delete,
        0x41 if ctrl => Key::A,
        0x43 if ctrl => Key::C,
        0x56 if ctrl => Key::V,
        0x58 if ctrl => Key::X,
        0x59 if ctrl => Key::Y,
        0x5A if ctrl => Key::Z,
        _ => return None,
    };
    Some(Stroke { key, shift, ctrl })
}

/// Puts UTF-16 code units back together.
#[derive(Default)]
pub(super) struct Units(Option<u16>);

impl Units {
    /// The character that `unit` completes, if it completes one.
    pub(super) fn take(&mut self, unit: u16) -> Option<char> {
        let first = self.0.take();
        if (0xD800..0xDC00).contains(&unit) {
            self.0 = Some(unit);
            return None;
        }
        let units = first.into_iter().chain([unit]);
        char::decode_utf16(units).next()?.ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_count_with_ctrl_only() {
        assert_eq!(stroke(0x56, false, false), None);
        assert_eq!(stroke(0x56, false, true).map(|s| s.key), Some(Key::V));
        assert_eq!(stroke(0x09, true, false).map(|s| s.key), Some(Key::BackTab));
        assert_eq!(stroke(0x70, false, false), None);
    }

    #[test]
    fn a_character_of_two_units_comes_out_whole() {
        let mut units = Units::default();
        assert_eq!(units.take(u16::from(b'a')), Some('a'));
        let mut both = [0; 2];
        let both = '\u{1F600}'.encode_utf16(&mut both);
        assert_eq!(units.take(both[0]), None);
        assert_eq!(units.take(both[1]), Some('\u{1F600}'));
        assert_eq!(units.take(0xDC00), None);
    }
}
