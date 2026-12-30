//! Typing into a page: text on its way to an editor, and the keys of a
//! text field with what they ask of the clipboard.
//!
//! The kit draws a field and knows its keys, the editor behind it knows
//! the text. What is left is the same on every page with a field, so it
//! stands here once.
//!
//! A text that belongs to the view, such as what is searched for, has its
//! editor in the page: [`Reply::type_key`], [`Reply::point_text`] and
//! [`Typing::enter`] work on that. A text that a model keeps, such as a
//! note, is only lent to the page. The page hands on what the user did to
//! it as a [`TextEdit`], and the app has it carried out by
//! [`Host::edit_text`](super::Host::edit_text).

use std::fmt;

use super::effect::{Effect, Reply};
use crate::edit::Editor;
use crate::ui::{Id, Pointed, Stroke, Typed};

/// Text on its way into the field that has the keyboard.
#[derive(Clone, PartialEq, Eq)]
pub enum Typing {
    /// A character was typed.
    Char(char),
    /// An input method is composing: what it shows so far, and where in
    /// it the caret is, in bytes.
    Composing { text: String, caret: Option<usize> },
    /// The composition is done: its result, or `None` to keep what was
    /// shown last.
    Composed(Option<String>),
    /// The composition was given up.
    Cancelled,
    /// What was on the clipboard, in answer to [`Effect::PasteText`].
    Pasted(String),
}

impl Typing {
    /// Puts the text into `editor`. Returns whether that changed it.
    pub fn enter(&self, editor: &mut Editor) -> bool {
        let before = editor.revision();
        match self {
            // Enter, Backspace and Tab also come in as characters, after
            // the key itself has already done its work.
            Self::Char(typed) if typed.is_control() => {}
            Self::Char(typed) => {
                editor.insert(typed.encode_utf8(&mut [0; 4]));
            }
            Self::Composing { text, caret } => editor.set_composition(text, *caret),
            Self::Composed(result) => {
                editor.commit_composition(result.as_deref());
            }
            Self::Cancelled => {
                editor.cancel_composition();
            }
            Self::Pasted(text) => {
                editor.paste(text);
            }
        }
        editor.revision() != before
    }
}

/// Says what kind of text came in and never what it says.
impl fmt::Debug for Typing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Char(_) => "Char(..)",
            Self::Composing { .. } => "Composing(..)",
            Self::Composed(_) => "Composed(..)",
            Self::Cancelled => "Cancelled",
            Self::Pasted(_) => "Pasted(..)",
        })
    }
}

/// Something the user did to a text field with the text of a model.
#[derive(Clone, Debug, PartialEq)]
pub enum TextEdit {
    Key(Stroke),
    Text(Typing),
    /// A press or a drag, with Shift held or not.
    Point {
        pointed: Pointed,
        shift: bool,
    },
}

impl TextEdit {
    /// Carries it out on `editor`, the text behind the field `id`.
    pub(super) fn carry_out(self, id: Id, editor: &mut Editor, reply: &mut Reply<'_>) {
        match self {
            Self::Key(stroke) => {
                reply.type_key(id, editor, stroke);
            }
            Self::Text(typing) => {
                typing.enter(editor);
            }
            Self::Point { pointed, shift } => reply.kit.point_text(id, editor, pointed, shift),
        }
    }
}

impl Reply<'_> {
    /// Hands a key to the text field `id` and the `editor` behind it, and
    /// asks the app for what the key wants from the clipboard. Returns
    /// whether the key was for the text; one that was not, such as Enter
    /// in a field of one line, is the page's to use.
    pub fn type_key(&mut self, id: Id, editor: &mut Editor, stroke: Stroke) -> bool {
        match self.kit.type_key(id, editor, stroke) {
            Typed::Unused => return false,
            Typed::Used => {}
            Typed::Copy => {
                if let Some(text) = editor.copy() {
                    self.ask(Effect::CopyText(text.to_owned().into()));
                }
            }
            Typed::Cut => {
                if let Some(text) = editor.cut() {
                    self.ask(Effect::CopyText(text.into()));
                }
            }
            Typed::Paste => self.ask(Effect::PasteText),
        }
        true
    }

    /// Hands a press or a drag on the text field `id`, as an
    /// [`Action::Point`](crate::ui::Action::Point) reports it, to the
    /// `editor` behind it.
    pub fn point_text(&mut self, id: Id, editor: &mut Editor, pointed: Pointed) {
        let shift = self.shift();
        self.kit.point_text(id, editor, pointed, shift);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::Mode;

    #[test]
    fn typed_text_goes_in_and_the_echo_of_a_key_does_not() {
        let mut editor = Editor::new(Mode::MultiLine);
        for typed in ['m', '\r', '\u{8}', '\t', '\u{1b}', '\u{e9}'] {
            let changed = Typing::Char(typed).enter(&mut editor);
            assert_eq!(changed, !typed.is_control(), "{typed:?}");
        }
        assert_eq!(editor.text(), "m\u{e9}");
    }

    #[test]
    fn a_composition_shows_until_it_is_done_or_given_up() {
        let mut editor = Editor::with_text(Mode::SingleLine, "a");
        let composing = |text: &str| Typing::Composing {
            text: text.to_owned(),
            caret: None,
        };
        assert!(composing("n").enter(&mut editor));
        assert!(composing("ni").enter(&mut editor));
        assert_eq!(editor.text(), "ani");
        assert!(Typing::Cancelled.enter(&mut editor));
        assert_eq!(editor.text(), "a");
        composing("ni").enter(&mut editor);
        Typing::Composed(Some("\u{4f60}".to_owned())).enter(&mut editor);
        assert_eq!(editor.text(), "a\u{4f60}");
        assert!(editor.composition().is_none());
    }

    #[test]
    fn typed_text_never_shows_up_in_debug_output() {
        let pasted = Typing::Pasted("geheim".to_owned());
        assert_eq!(format!("{pasted:?}"), "Pasted(..)");
    }
}
