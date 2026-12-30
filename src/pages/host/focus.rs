//! Where the keyboard is, per page: a page that comes back finds the
//! keyboard on the control it was on.

use super::super::page::{PageId, group_id};
use crate::ui::{Frame, Id};

/// Whether the element `id` is part of what `page` drew in `frame`.
pub(super) fn is_inside(frame: &Frame, id: Id, page: PageId) -> bool {
    let group = group_id(page);
    let mut at = frame.get(id);
    // A frame is a tree, but nothing here depends on that being true.
    for _ in 0..frame.elements().len() {
        match at {
            Some(element) if element.id == group => return true,
            Some(element) => at = element.parent.and_then(|parent| frame.get(parent)),
            None => return false,
        }
    }
    false
}

/// The page whose element `id` is, among `pages`.
pub(super) fn owner(frame: &Frame, id: Id, pages: &[PageId]) -> Option<PageId> {
    pages
        .iter()
        .copied()
        .find(|page| is_inside(frame, id, *page))
}

/// Focus that waits for a page to come to rest: its controls are not on
/// screen before that.
#[derive(Clone, Copy, Debug)]
struct Pending {
    page: PageId,
    /// The control, or `None` for the one the page wants it on first.
    id: Option<Id>,
    ring: bool,
}

/// The control each page had the keyboard on when the user left it.
#[derive(Debug, Default)]
pub(super) struct Memory {
    left: Vec<(PageId, Id)>,
    pending: Option<Pending>,
}

impl Memory {
    pub(super) fn remember(&mut self, page: PageId, id: Id) {
        self.forget(page);
        self.left.push((page, id));
    }

    fn forget(&mut self, page: PageId) {
        self.left.retain(|(left, _)| *left != page);
    }

    /// The control `page` had the keyboard on. It is handed out once.
    pub(super) fn recall(&mut self, page: PageId) -> Option<Id> {
        let (_, id) = *self.left.iter().find(|(left, _)| *left == page)?;
        self.forget(page);
        Some(id)
    }

    /// Asks for the keyboard on `id` of `page` once that page has come
    /// to rest, with the ring showing or not.
    pub(super) fn give_later(&mut self, page: PageId, id: Id, ring: bool) {
        self.pending = Some(Pending {
            page,
            id: Some(id),
            ring,
        });
    }

    /// The panel opens on `page`, which says itself where the keyboard
    /// goes first.
    pub(super) fn expect(&mut self, page: PageId) {
        self.pending = Some(Pending {
            page,
            id: None,
            ring: false,
        });
    }

    /// Whether a control is waiting to get the keyboard.
    pub(super) fn is_waiting(&self) -> bool {
        self.pending.is_some_and(|pending| pending.id.is_some())
    }

    /// The focus that was waiting for `page` to come to rest.
    pub(super) fn due(&mut self, page: PageId) -> Option<(Option<Id>, bool)> {
        let pending = self.pending.filter(|pending| pending.page == page)?;
        self.pending = None;
        Some((pending.id, pending.ring))
    }

    /// Drops the focus that was waiting: the user went somewhere else.
    pub(super) fn cancel(&mut self) {
        self.pending = None;
    }

    pub(super) fn clear(&mut self) {
        self.left.clear();
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;
    use crate::ui::Role;

    const RECT: Rect = Rect::new(0.0, 0.0, 10.0, 10.0);
    const BUTTON: Id = Id::new("button");
    const ROW: Id = Id::new("row");
    const LIST: Id = Id::new("list");
    const TAB: Id = Id::new("tab");

    fn frame() -> Frame {
        let mut frame = Frame::default();
        frame.add(TAB, Role::Tab, RECT);
        frame.add(group_id(PageId::Home), Role::Group, RECT);
        frame.open(group_id(PageId::Home));
        frame.add(BUTTON, Role::Button, RECT);
        frame.add(LIST, Role::List, RECT);
        frame.open(LIST);
        frame.add(ROW, Role::ListItem, RECT);
        frame.close();
        frame.close();
        frame
    }

    #[test]
    fn an_element_belongs_to_the_page_it_was_drawn_in_however_deep() {
        let frame = frame();
        assert!(is_inside(&frame, BUTTON, PageId::Home));
        assert!(is_inside(&frame, ROW, PageId::Home));
        assert!(!is_inside(&frame, TAB, PageId::Home));
        assert!(!is_inside(&frame, ROW, PageId::Notes));
        assert!(!is_inside(&frame, Id::new("gone"), PageId::Home));
        let pages = [PageId::Notes, PageId::Home];
        assert_eq!(owner(&frame, ROW, &pages), Some(PageId::Home));
        assert_eq!(owner(&frame, TAB, &pages), None);
    }

    #[test]
    fn a_page_gets_its_focus_back_once() {
        let mut memory = Memory::default();
        memory.remember(PageId::Home, BUTTON);
        memory.remember(PageId::Notes, ROW);
        memory.remember(PageId::Home, ROW);
        assert_eq!(memory.recall(PageId::Home), Some(ROW));
        assert_eq!(memory.recall(PageId::Home), None);
        assert_eq!(memory.recall(PageId::Notes), Some(ROW));
    }

    #[test]
    fn waiting_focus_is_for_one_page_and_is_given_once() {
        let mut memory = Memory::default();
        memory.give_later(PageId::Notes, ROW, true);
        assert!(memory.is_waiting());
        assert_eq!(memory.due(PageId::Home), None);
        assert_eq!(memory.due(PageId::Notes), Some((Some(ROW), true)));
        assert_eq!(memory.due(PageId::Notes), None);
        memory.give_later(PageId::Notes, ROW, false);
        memory.cancel();
        assert_eq!(memory.due(PageId::Notes), None);
    }

    #[test]
    fn a_page_the_panel_opens_on_is_asked_where_the_keyboard_goes() {
        let mut memory = Memory::default();
        memory.expect(PageId::Notes);
        // Nothing is known to want the keyboard yet.
        assert!(!memory.is_waiting());
        assert_eq!(memory.due(PageId::Notes), Some((None, false)));
    }
}
