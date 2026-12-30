//! Who has the keyboard: whether the panel has a use for it at all, and
//! where it goes when a page makes way for another.

use super::super::effect::{Effect, Reply};
use super::super::page::PageId;
use super::super::typing::TextEdit;
use super::{Host, focus, switcher};
use crate::edit::Editor;
use crate::geometry::Rect;
use crate::ui::{Id, Role};

/// What turned the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum By {
    Pointer,
    /// The user has the keyboard, and keeps it: something on the new page
    /// has to have the focus.
    Keys,
}

impl Host {
    /// Whether keys have somewhere to go: a text field has the focus, or
    /// the user is finding their way with the keyboard.
    pub(super) fn has_use_for_keyboard(&self) -> bool {
        let interaction = self.kit.interaction();
        self.focus.is_waiting()
            || interaction
                .focused()
                .is_some_and(|id| interaction.pointing(id).ring || self.is_text_field(id))
    }

    fn is_text_field(&self, id: Id) -> bool {
        let element = self.kit.frame().get(id);
        element.is_some_and(|element| element.role == Role::TextField)
    }

    /// Where the caret stands on the panel while a text field has the
    /// keyboard: the window of an input method opens beside it.
    pub fn caret_rect(&self) -> Option<Rect> {
        let focused = self.kit.interaction().focused()?;
        if !self.is_text_field(focused) {
            return None;
        }
        self.kit.caret_rect(focused)
    }

    /// Carries out what the user did to the text field `id`, for a text
    /// that a model keeps: `editor` is the one behind that field. Returns
    /// what the edit asks for in turn, which is the clipboard.
    pub fn edit_text(&mut self, id: Id, editor: &mut Editor, edit: TextEdit) -> Vec<Effect> {
        let mut effects = Vec::new();
        let mut reply = Reply::new(&mut self.kit, self.shift, &mut effects);
        edit.carry_out(id, editor, &mut reply);
        effects
    }

    /// The page that is open has come to rest: it gets the focus that was
    /// waiting for it, or puts it where it wants it first.
    pub(super) fn arrived(&mut self) {
        let Some(page) = self.current() else {
            return;
        };
        let Some((id, ring)) = self.focus.due(page) else {
            return;
        };
        let id = id.or_else(|| self.first_focus(page));
        if id.is_some() {
            self.kit.interaction_mut().set_focus(id, ring);
        }
    }

    fn first_focus(&mut self, page: PageId) -> Option<Id> {
        self.book.page(page)?.first_focus()
    }

    /// The strip left the page `from` for another. The focus goes along:
    /// to the control it was on when the page was left, to the one the
    /// page wants it on first, or to the tab of the page. Someone who
    /// walks along the switcher with the keys stays on it.
    pub(super) fn turned(&mut self, from: Option<PageId>, by: By) {
        let (Some(from), Some(to)) = (from, self.current()) else {
            return;
        };
        if from == to {
            return;
        }
        self.focus.cancel();
        let focused = self.kit.interaction().focused();
        let ring =
            by == By::Keys || focused.is_some_and(|id| self.kit.interaction().pointing(id).ring);
        if let Some(id) = focused {
            if focus::is_inside(self.kit.frame(), id, from) {
                self.focus.remember(from, id);
            } else if ring {
                let tab = switcher::tab_id(to);
                self.kit.interaction_mut().set_focus(Some(tab), ring);
                return;
            }
        }
        let recalled = self.focus.recall(to);
        match recalled.or_else(|| self.first_focus(to)) {
            Some(id) => {
                // Its controls are not on screen before the page has
                // come to rest.
                self.kit.interaction_mut().set_focus(None, false);
                self.focus.give_later(to, id, ring);
            }
            None => {
                let tab = ring.then(|| switcher::tab_id(to));
                self.kit.interaction_mut().set_focus(tab, ring);
            }
        }
    }
}
