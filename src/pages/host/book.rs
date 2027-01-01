//! The pages the host has: which there are, in what order they stand,
//! and the ones that live while the panel is open.

use super::super::ai::AiPage;
use super::super::calendar::Calendar;
use super::super::calls::Calls;
use super::super::clipboard::Clipboard;
use super::super::context::Context;
use super::super::focus::Focus;
use super::super::home::Home;
use super::super::mail::Mail;
use super::super::media::MediaPage;
use super::super::notes::Notes;
use super::super::notifications::Notifications;
use super::super::page::{Page, PageId, Wants};
use super::super::relevant::has_use;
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
    (PageId::Mail, make::<Mail>),
];

pub(super) struct Book {
    shelf: Vec<(PageId, Factory)>,
    /// The pages that are switched on, in the order of the settings.
    all: Vec<PageId>,
    /// The pages of the switcher: those of `all` that stand in the row
    /// now. All of them while the panel is not open.
    order: Vec<PageId>,
    /// Only the pages with a use stand in the row.
    only_useful: bool,
    /// The pages that were asked for since the panel closed.
    asked: Vec<PageId>,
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
            all: Vec::new(),
            order: Vec::new(),
            only_useful: false,
            asked: Vec::new(),
            open: Vec::new(),
            on_screen: Vec::new(),
        };
        book.arrange(&PageSettings::default());
        book
    }

    /// Takes over which pages show and in what order. Returns whether
    /// that changed anything, and then the row holds all of them until it
    /// is decided again.
    pub(super) fn arrange(&mut self, settings: &PageSettings) -> bool {
        let has = |page: &PageId| self.shelf.iter().any(|(made, _)| made == page);
        let mut all: Vec<PageId> = settings.visible().into_iter().filter(has).collect();
        if all.is_empty() {
            // The settings show only pages that do not exist yet.
            all.extend(self.shelf.first().map(|(page, _)| *page));
        }
        let changed = all != self.all || settings.only_useful != self.only_useful;
        self.only_useful = settings.only_useful;
        if changed {
            self.order.clone_from(&all);
            self.all = all;
        }
        changed
    }

    /// Puts the pages in the row that have a use now, that were asked
    /// for, or that are `open`: the page under the user never goes. The
    /// row is never empty. Returns whether it changed.
    pub(super) fn decide(&mut self, cx: &Context<'_>, open: Option<PageId>) -> bool {
        let stays = |page: &PageId| {
            !self.only_useful
                || Some(*page) == open
                || self.asked.contains(page)
                || has_use(*page, cx)
        };
        let mut order: Vec<PageId> = self.all.iter().copied().filter(stays).collect();
        if order.is_empty() {
            order.extend(self.all.first().copied());
        }
        let changed = order != self.order;
        self.order = order;
        changed
    }

    /// Puts a page that is switched on in the row, where it belongs, and
    /// keeps it there until the panel closes. Returns whether the row
    /// changed.
    pub(super) fn ask(&mut self, page: PageId) -> bool {
        if !self.has(page) {
            return false;
        }
        if !self.asked.contains(&page) {
            self.asked.push(page);
        }
        if self.order.contains(&page) {
            return false;
        }
        let row = std::mem::take(&mut self.order);
        let stays = |other: &PageId| *other == page || row.contains(other);
        self.order = self.all.iter().copied().filter(stays).collect();
        true
    }

    /// Whether `page` can be shown at all.
    pub(super) fn has(&self, page: PageId) -> bool {
        self.all.contains(&page)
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
        self.asked.clear();
        self.order.clone_from(&self.all);
    }

    pub(super) fn is_open(&self) -> bool {
        !self.open.is_empty()
    }
}
