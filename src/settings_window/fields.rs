//! The text fields of the window and the editors behind them.

use crate::edit::{Editor, Mode};
use crate::ui::Id;

pub(super) const LINK: Id = Id::new("settings.field.link");
pub(super) const NAME: Id = Id::new("settings.field.name");
pub(super) const RENAME: Id = Id::new("settings.field.rename");
pub(super) const APP: Id = Id::new("settings.field.app");

/// No derived `Debug`: the link field holds a secret.
pub(super) struct Fields {
    pub(super) link: Editor,
    pub(super) name: Editor,
    pub(super) rename: Editor,
    pub(super) app: Editor,
}

impl Default for Fields {
    fn default() -> Self {
        let line = || Editor::new(Mode::SingleLine);
        Self {
            link: line(),
            name: line(),
            rename: line(),
            app: line(),
        }
    }
}

impl Fields {
    pub(super) fn get(&self, id: Id) -> Option<&Editor> {
        match id {
            LINK => Some(&self.link),
            NAME => Some(&self.name),
            RENAME => Some(&self.rename),
            APP => Some(&self.app),
            _ => None,
        }
    }

    pub(super) fn get_mut(&mut self, id: Id) -> Option<&mut Editor> {
        match id {
            LINK => Some(&mut self.link),
            NAME => Some(&mut self.name),
            RENAME => Some(&mut self.rename),
            APP => Some(&mut self.app),
            _ => None,
        }
    }
}

/// An editor with `text` in it, the caret behind it.
pub(super) fn filled(text: &str) -> Editor {
    let mut editor = Editor::new(Mode::SingleLine);
    editor.insert(text);
    editor
}
