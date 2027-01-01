//! The text fields of the window and the editors behind them.

use crate::edit::{Editor, Mode};
use crate::platform::protect::Plain;
use crate::ui::Id;

pub(super) const LINK: Id = Id::new("settings.field.link");
pub(super) const NAME: Id = Id::new("settings.field.name");
pub(super) const RENAME: Id = Id::new("settings.field.rename");
pub(super) const SERVER: Id = Id::new("settings.field.server");
pub(super) const USER: Id = Id::new("settings.field.user");
pub(super) const PASSWORD: Id = Id::new("settings.field.password");
pub(super) const APP: Id = Id::new("settings.field.app");
pub(super) const MAIL_ADDRESS: Id = Id::new("settings.field.mail-address");
pub(super) const MAIL_SERVER: Id = Id::new("settings.field.mail-server");
pub(super) const MAIL_PASSWORD: Id = Id::new("settings.field.mail-password");

/// Whether what is typed in a field is a secret, which cannot be copied. A
/// link to a calendar is a key to what is in it.
pub(super) fn is_secret(field: Id) -> bool {
    [LINK, PASSWORD, MAIL_PASSWORD].contains(&field)
}

/// No derived `Debug`: some fields hold a secret.
pub(super) struct Fields {
    pub(super) link: Editor,
    pub(super) name: Editor,
    pub(super) rename: Editor,
    pub(super) app: Editor,
    pub(super) mail_address: Editor,
    pub(super) mail_server: Editor,
    pub(super) mail_password: Editor,
    pub(super) server: Editor,
    pub(super) user: Editor,
    pub(super) password: Editor,
}

impl Default for Fields {
    fn default() -> Self {
        let line = || Editor::new(Mode::SingleLine);
        Self {
            link: line(),
            name: line(),
            rename: line(),
            app: line(),
            mail_address: line(),
            mail_server: line(),
            mail_password: line(),
            server: line(),
            user: line(),
            password: line(),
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
            MAIL_ADDRESS => Some(&self.mail_address),
            MAIL_SERVER => Some(&self.mail_server),
            MAIL_PASSWORD => Some(&self.mail_password),
            SERVER => Some(&self.server),
            USER => Some(&self.user),
            PASSWORD => Some(&self.password),
            _ => None,
        }
    }

    pub(super) fn get_mut(&mut self, id: Id) -> Option<&mut Editor> {
        match id {
            LINK => Some(&mut self.link),
            NAME => Some(&mut self.name),
            RENAME => Some(&mut self.rename),
            APP => Some(&mut self.app),
            MAIL_ADDRESS => Some(&mut self.mail_address),
            MAIL_SERVER => Some(&mut self.mail_server),
            MAIL_PASSWORD => Some(&mut self.mail_password),
            SERVER => Some(&mut self.server),
            USER => Some(&mut self.user),
            PASSWORD => Some(&mut self.password),
            _ => None,
        }
    }
}

impl Fields {
    /// What was typed as a password, which is not kept here any longer.
    pub(super) fn take_password(&mut self) -> Plain {
        let typed = std::mem::replace(&mut self.password, filled(""));
        Plain::from(typed.into_text().into_bytes())
    }
}

/// An editor with `text` in it, the caret behind it.
pub(super) fn filled(text: &str) -> Editor {
    let mut editor = Editor::new(Mode::SingleLine);
    editor.insert(text);
    editor
}
