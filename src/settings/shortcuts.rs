//! The shortcuts that work anywhere on the desktop.

use super::section::Stored;
use super::shortcut::Shortcut;
use crate::json::Value;

impl Stored for Shortcut {
    fn from_json(value: &Value) -> Option<Self> {
        value.as_str().and_then(|text| Self::parse(text).ok())
    }

    fn to_json(&self) -> Value {
        Value::from(self.to_string())
    }
}

section! {
    /// The shortcuts that work anywhere on the desktop.
    Shortcuts, "shortcuts";
    /// Hides the panel and brings it back.
    Toggle => toggle: Shortcut = Shortcut::TOGGLE;
    /// Opens the clipboard page.
    Clipboard => clipboard: Shortcut = Shortcut::CLIPBOARD;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_documented_shortcuts() {
        let shortcuts = Shortcuts::default();
        assert_eq!(shortcuts.toggle.to_string(), "Ctrl+Alt+N");
        assert_eq!(shortcuts.clipboard.to_string(), "Ctrl+Alt+V");
        // Built without the parser, so check that it agrees with them.
        assert_eq!(Shortcut::parse("Ctrl+Alt+N"), Ok(shortcuts.toggle));
        assert_eq!(Shortcut::parse("Ctrl+Alt+V"), Ok(shortcuts.clipboard));
    }

    #[test]
    fn a_shortcut_is_stored_as_text() {
        let shortcut = Shortcut::parse("win+shift+f5").unwrap();
        assert_eq!(shortcut.to_json(), Value::from("Shift+Win+F5"));
        assert_eq!(
            Shortcut::from_json(&Value::from("Shift+Win+F5")),
            Some(shortcut)
        );
    }

    #[test]
    fn text_that_is_no_usable_shortcut_is_not_read() {
        for text in ["", "N", "Shift+N", "Ctrl+Alt", "Ctrl+Alt+;"] {
            assert_eq!(Shortcut::from_json(&Value::from(text)), None, "{text}");
        }
        assert_eq!(Shortcut::from_json(&Value::from(78_i64)), None);
        assert_eq!(Shortcut::from_json(&Value::Null), None);
    }
}
