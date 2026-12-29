//! Keyboard shortcuts such as `Ctrl+Alt+N`: reading them, writing them and
//! checking what they would cost the user.
//!
//! A shortcut is registered with Windows for the whole desktop, so it takes
//! its key combination away from every other program. That is why a
//! shortcut needs Ctrl, Alt or the Windows key: Shift alone would swallow a
//! capital letter.

mod altgr;

use std::fmt;

use crate::strings::{Lang, Text};

pub use altgr::{AltGrClash, Layout, altgr_clashes, clash_sentence};

/// The keys held down together with the key of a shortcut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

impl Modifiers {
    /// The modifier called `name`, if it is one.
    fn named(&mut self, name: &str) -> Option<&mut bool> {
        match name.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => Some(&mut self.ctrl),
            "alt" => Some(&mut self.alt),
            "shift" => Some(&mut self.shift),
            "win" | "windows" => Some(&mut self.win),
            _ => None,
        }
    }
}

/// Keys with a name of their own, with their Windows virtual-key code. The
/// first name of a code is the one that is written; the others are only
/// understood.
const NAMED_KEYS: [(&str, u8); 18] = [
    ("Space", 0x20),
    ("Tab", 0x09),
    ("Enter", 0x0D),
    ("Return", 0x0D),
    ("Esc", 0x1B),
    ("Escape", 0x1B),
    ("Backspace", 0x08),
    ("Delete", 0x2E),
    ("Del", 0x2E),
    ("Insert", 0x2D),
    ("Home", 0x24),
    ("End", 0x23),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
];

/// Virtual-key code of `F1`; the other function keys follow it.
const F1: u8 = 0x70;
const FUNCTION_KEYS: u8 = 24;

/// The key of a shortcut: a letter, a digit of the top row, a function key
/// or one of a few named keys. Punctuation keys are left out, because which
/// key carries which sign differs from keyboard to keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(u8);

impl Key {
    /// The key for a name such as `N`, `7`, `F5` or `Space`. Upper and
    /// lower case are the same.
    pub fn from_name(name: &str) -> Option<Self> {
        if let [byte] = name.as_bytes() {
            let upper = byte.to_ascii_uppercase();
            return (upper.is_ascii_uppercase() || upper.is_ascii_digit()).then_some(Self(upper));
        }
        let function_key = name
            .strip_prefix(['F', 'f'])
            .filter(|number| !number.starts_with(['0', '+']))
            .and_then(|number| number.parse::<u8>().ok())
            .filter(|number| (1..=FUNCTION_KEYS).contains(number))
            .map(|number| Self(F1 + number - 1));
        function_key.or_else(|| {
            NAMED_KEYS
                .iter()
                .find(|(known, _)| known.eq_ignore_ascii_case(name))
                .map(|(_, code)| Self(*code))
        })
    }

    /// The key for a Windows virtual-key code, if a shortcut can use it.
    pub fn from_virtual_key(code: u16) -> Option<Self> {
        let key = Self(u8::try_from(code).ok()?);
        (key.character().is_some() || key.function_number().is_some() || key.special().is_some())
            .then_some(key)
    }

    /// The Windows virtual-key code, as hotkey registration wants it.
    pub const fn virtual_key(self) -> u16 {
        self.0 as u16
    }

    /// The letter or digit on the key, for keys that have one.
    pub fn character(self) -> Option<char> {
        (self.0.is_ascii_uppercase() || self.0.is_ascii_digit()).then_some(char::from(self.0))
    }

    fn function_number(self) -> Option<u8> {
        (F1..F1 + FUNCTION_KEYS)
            .contains(&self.0)
            .then(|| self.0 - F1 + 1)
    }

    fn special(self) -> Option<&'static str> {
        NAMED_KEYS
            .iter()
            .find(|(_, code)| *code == self.0)
            .map(|(name, _)| *name)
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(character) = self.character() {
            write!(f, "{character}")
        } else if let Some(number) = self.function_number() {
            write!(f, "F{number}")
        } else {
            f.write_str(self.special().unwrap_or_default())
        }
    }
}

/// Why a shortcut cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShortcutError {
    /// There is no key besides the modifiers.
    NoKey,
    /// There is more than one key besides the modifiers.
    TooManyKeys,
    /// Neither Ctrl, Alt nor the Windows key is part of it.
    NoModifier,
    /// This part is not a key a shortcut can use.
    UnknownKey(String),
}

impl ShortcutError {
    /// A short sentence for the person choosing the shortcut.
    pub fn sentence(&self, lang: Lang) -> String {
        match self {
            Self::NoKey => Text::ShortcutNeedsKey.get(lang).to_owned(),
            Self::TooManyKeys => Text::ShortcutOneKey.get(lang).to_owned(),
            Self::NoModifier => Text::ShortcutNeedsModifier.get(lang).to_owned(),
            Self::UnknownKey(key) => format!("{}: {key}", Text::ShortcutUnknownKey.get(lang)),
        }
    }
}

/// A key combination that works anywhere on the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    modifiers: Modifiers,
    key: Key,
}

impl Shortcut {
    /// `Ctrl+Alt+N`: hides the panel and brings it back, unless changed.
    pub const TOGGLE: Self = Self::ctrl_alt(b'N');

    /// `Ctrl+Alt+V`: opens the clipboard page, unless changed.
    pub const CLIPBOARD: Self = Self::ctrl_alt(b'V');

    const fn ctrl_alt(letter: u8) -> Self {
        let modifiers = Modifiers {
            ctrl: true,
            alt: true,
            shift: false,
            win: false,
        };
        Self {
            modifiers,
            key: Key(letter),
        }
    }

    pub fn new(modifiers: Modifiers, key: Key) -> Result<Self, ShortcutError> {
        if modifiers.ctrl || modifiers.alt || modifiers.win {
            Ok(Self { modifiers, key })
        } else {
            Err(ShortcutError::NoModifier)
        }
    }

    /// Reads a shortcut such as `Ctrl+Alt+N`. Case, spaces around the plus
    /// signs and the order of the parts do not matter.
    pub fn parse(text: &str) -> Result<Self, ShortcutError> {
        let mut modifiers = Modifiers::default();
        let mut key = None;
        for part in text.split('+').map(str::trim) {
            if part.is_empty() {
                return Err(ShortcutError::NoKey);
            }
            if let Some(held) = modifiers.named(part) {
                *held = true;
                continue;
            }
            let Some(parsed) = Key::from_name(part) else {
                return Err(ShortcutError::UnknownKey(part.to_owned()));
            };
            if key.replace(parsed).is_some() {
                return Err(ShortcutError::TooManyKeys);
            }
        }
        Self::new(modifiers, key.ok_or(ShortcutError::NoKey)?)
    }

    pub const fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    pub const fn key(&self) -> Key {
        self.key
    }
}

/// Writes the shortcut the one way it is always written: `Ctrl`, `Alt`,
/// `Shift`, `Win`, then the key.
impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let held = [
            (self.modifiers.ctrl, "Ctrl+"),
            (self.modifiers.alt, "Alt+"),
            (self.modifiers.shift, "Shift+"),
            (self.modifiers.win, "Win+"),
        ];
        for (_, name) in held.iter().filter(|(down, _)| *down) {
            f.write_str(name)?;
        }
        write!(f, "{}", self.key)
    }
}

#[cfg(test)]
mod tests;
