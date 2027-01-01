//! The shortcuts that work anywhere on the desktop.

use super::section::Stored;
use super::shortcut::Shortcut;
use crate::json::Value;

/// The word in the settings file for an action that has no shortcut.
const NONE: &str = "none";

impl Stored for Option<Shortcut> {
    fn from_json(value: &Value) -> Option<Self> {
        match value.as_str()? {
            NONE => Some(None),
            text => Shortcut::parse(text).ok().map(Some),
        }
    }

    fn to_json(&self) -> Value {
        Value::from(self.map_or_else(|| NONE.to_owned(), |shortcut| shortcut.to_string()))
    }
}

section! {
    /// The shortcuts that work anywhere on the desktop.
    Shortcuts, "shortcuts";
    /// Hides the panel and brings it back.
    Toggle => toggle: Option<Shortcut> = Some(Shortcut::TOGGLE);
    /// Opens the clipboard page.
    Clipboard => clipboard: Option<Shortcut> = Some(Shortcut::CLIPBOARD);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_documented_shortcuts() {
        let shortcuts = Shortcuts::default();
        // Built without the parser, so check that it agrees with them.
        assert_eq!(Shortcut::parse("Ctrl+Alt+N").ok(), shortcuts.toggle);
        assert_eq!(Shortcut::parse("Ctrl+Alt+V").ok(), shortcuts.clipboard);
    }

    #[test]
    fn a_shortcut_is_stored_as_text() {
        let shortcut = Some(Shortcut::parse("win+shift+f5").unwrap());
        assert_eq!(shortcut.to_json(), Value::from("Shift+Win+F5"));
        assert_eq!(
            Stored::from_json(&Value::from("Shift+Win+F5")),
            Some(shortcut)
        );
    }

    #[test]
    fn no_shortcut_is_a_choice_that_is_kept() {
        let none: Option<Shortcut> = None;
        assert_eq!(Stored::from_json(&none.to_json()), Some(none));
    }

    #[test]
    fn text_that_is_no_usable_shortcut_is_not_read() {
        let read = <Option<Shortcut> as Stored>::from_json;
        for text in ["", "N", "Shift+N", "Ctrl+Alt", "Ctrl+Alt+;"] {
            assert_eq!(read(&Value::from(text)), None, "{text}");
        }
        assert_eq!(read(&Value::from(78_i64)), None);
        assert_eq!(read(&Value::Null), None);
    }
}
