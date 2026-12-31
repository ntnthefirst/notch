//! The pages the host has: which there are, in what order they stand,
//! and the ones that live while the panel is open.

use super::super::ai::AiPage;
use super::super::calendar::Calendar;
use super::super::calls::Calls;
use super::super::clipboard::Clipboard;
use super::super::context::Context;
use super::super::focus::Focus;
use super::super::home::Home;
use super::super::media::MediaPage;
use super::super::notes::Notes;
use super::super::notifications::Notifications;
use super::super::page::{Page, PageId, Wants};
use super::super::tray::Tray;
use super::super::widgets::Widgets;
use crate::settings::pages::Pages as PageSettings;
use crate::ui::Id;

/// Makes a page when the panel opens on it for the first time.
pub type Factory = fn() -> Box<dyn Page>;

fn make<P: Page + Default + 'static>() -> Box<dyn Page> {
    Box::<P>::default()
}

/// Every page there is. A page adds one line here; until it does, the
/// switcher leaves it out, whatever the settings say.
pub const SHELF: &[(PageId, Factory)] = &[
    (PageId::Home, make::<Home>),
    (PageId::Media, make::<MediaPage>),
    (PageId::Calendar, make::<Calendar>),
    (PageId::Tray, make::<Tray>),
    (PageId::Clipboard, make::<Clipboard>),
    (PageId::Notes, make::<Notes>),
    (PageId::Calls, make::<Calls>),
    (PageId::Notifications, make::<Notifications>),
    (PageId::Ai, make::<AiPage>),
    (PageId::Widgets, make::<Widgets>),
    (PageId::Focus, make::<Focus>),
];

pub(super) struct Book {
    shelf: Vec<(PageId, Factory)>,
    /// The pages of the switcher, in the order of the settings.
    order: Vec<PageId>,
    /// The pages that were made since the panel opened. They keep what
    /// the user left in them until it closes.
    open: Vec<Box<dyn Page>>,
    /// The pages that were drawn in the last frame.
    on_screen: Vec<PageId>,
}

impl Book {
    pub(super) fn new(shelf: &[(PageId, Factory)]) -> Self {
        let mut book = Self {
            shelf: shelf.to_vec(),
            order: Vec::new(),
            open: Vec::new(),
            on_screen: Vec::new(),
        };
        book.arrange(&PageSettings::default());
        book
    }

    /// Takes over which pages show and in what order. Returns whether
    /// that changed anything.
    pub(super) fn arrange(&mut self, settings: &PageSettings) -> bool {
        let has = |page: &PageId| self.shelf.iter().any(|(made, _)| made == page);
        let mut order: Vec<PageId> = settings.visible().into_iter().filter(has).collect();
        if order.is_empty() {
            // The settings show only pages that do not exist yet.
            order.extend(self.shelf.first().map(|(page, _)| *page));
        }
        let changed = order != self.order;
        self.order = order;
        changed
    }

    pub(super) fn order(&self) -> &[PageId] {
        &self.order
    }

    pub(super) fn index_of(&self, page: PageId) -> Option<usize> {
        self.order.iter().position(|shown| *shown == page)
    }

    pub(super) fn at(&self, index: usize) -> Option<PageId> {
        self.order.get(index).copied()
    }

    /// The page, made now when the panel had not shown it yet.
    pub(super) fn page(&mut self, id: PageId) -> Option<&mut dyn Page> {
        if !self.open.iter().any(|page| page.id() == id) {
            let (_, factory) = self.shelf.iter().find(|(made, _)| *made == id)?;
            self.open.push(factory());
        }
        let page = self.open.iter_mut().find(|page| page.id() == id)?;
        Some(page.as_mut())
    }

    /// Takes over which pages the next frame draws, and tells the pages
    /// that come and the ones that go.
    pub(super) fn show(&mut self, pages: &[PageId], cx: &Context<'_>) {
        let before = std::mem::take(&mut self.on_screen);
        for id in before.iter().filter(|id| !pages.contains(id)) {
            if let Some(page) = self.page(*id) {
                page.hidden();
            }
        }
        for id in pages.iter().filter(|id| !before.contains(id)) {
            if let Some(page) = self.page(*id) {
                page.shown(cx);
            }
        }
        self.on_screen = pages.to_vec();
    }

    pub(super) fn on_screen(&self) -> &[PageId] {
        &self.on_screen
    }

    /// The text of the field `id`, from the page it is on.
    pub(super) fn text_of<'a>(&'a self, id: Id, cx: &Context<'a>) -> Option<&'a str> {
        self.open.iter().find_map(|page| page.text_of(id, cx))
    }

    /// What the pages on screen want kept going.
    pub(super) fn wants(&self, cx: &Context<'_>) -> Wants {
        self.open
            .iter()
            .filter(|page| self.on_screen.contains(&page.id()))
            .fold(Wants::NONE, |all, page| all.and(page.wants(cx)))
    }

    /// The panel closed: every page leaves the screen and is dropped,
    /// with what the user left in it.
    pub(super) fn close(&mut self) {
        for page in &mut self.open {
            if self.on_screen.contains(&page.id()) {
                page.hidden();
            }
        }
        self.on_screen.clear();
        self.open.clear();
    }

    pub(super) fn is_open(&self) -> bool {
        !self.open.is_empty()
    }
}
