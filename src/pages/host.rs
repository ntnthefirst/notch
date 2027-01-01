//! The host of the pages: which pages there are and in what order, the
//! one that is open, the strip they are swiped along, the page switcher,
//! and the keyboard between them. The window draws the shell and calls
//! the host for what is on it.

mod book;
mod corner;
mod drag;
mod draw;
mod drops;
mod focus;
mod input;
mod keyboard;
mod request;
mod strip;
mod switcher;
mod wheel;

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;

use super::context::Context;
use super::effect::How;
use super::page::{PageId, Want, Wants};
use super::shared::Placements;
use super::small::{NOTCH, Small};
use super::smart::Ranking;
use crate::geometry::{Point, Rect};
use crate::render::Result;
use crate::settings::appearance::{Appearance, Bubble as BubbleFill};
use crate::settings::general::Mode;
use crate::settings::pages::Pages as PageSettings;
use crate::theme::bubble::{Filled, filled};
use crate::ui::{Id, Kit};
use book::Book;
use drag::Pull;
use focus::Memory;
use strip::Strip;
use switcher::Bubble;
use wheel::Swipe;

pub use book::{Factory, SHELF};
pub use draw::Between;

/// What the host drew last, which is what the user acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Face {
    /// Nothing: the notch is hidden.
    Hidden,
    Small,
    /// The notch is growing or shrinking between small and open.
    Between,
    Open,
}

pub struct Host {
    kit: Kit,
    book: Book,
    strip: Strip,
    /// The bubble that marks a tab of the switcher.
    bubble: Bubble,
    /// Whether the user keeps the small notch on screen.
    pinned: bool,
    /// What the bubbles in the band are filled with. `None` is glass.
    fill: Option<Filled>,
    /// The page the user chose to have the panel open on.
    opening: PageId,
    /// Whether that is the page that was open last, and which one it was.
    remember: bool,
    last: Option<PageId>,
    /// A page that was asked for while the panel was not open.
    asked: Option<PageId>,
    small: Small,
    /// What the small notch shows, kept so it does not flicker.
    ranking: Ranking,
    face: Face,
    /// The shared elements of the small notch and of the open panel, as
    /// each placed them in its last frame.
    small_placed: Placements,
    open_placed: Placements,
    focus: Memory,
    /// The last press or key, and what was held down with it.
    how: How,
    /// Where the button went down on an element, until the pointer has
    /// travelled far enough to take something along.
    grip: Option<Point>,
    /// The window lost the keyboard to another app, and the user has not
    /// touched the panel since: it is not asked back.
    blurred: bool,
    /// A press that may pull at something on the page.
    pull: Pull,
    /// Whom the turning of the wheel that is going on belongs to.
    swipe: Swipe,
}

impl Host {
    /// A host with every page there is.
    pub fn new() -> Result<Self> {
        Self::with_pages(SHELF)
    }

    /// A host with the pages of `shelf` only.
    pub fn with_pages(shelf: &[(PageId, Factory)]) -> Result<Self> {
        let book = Book::new(shelf);
        let mut strip = Strip::default();
        strip.recount(book.order().len());
        Ok(Self {
            kit: Kit::new()?,
            book,
            strip,
            bubble: Bubble::default(),
            pinned: false,
            fill: filled(Appearance::default().bubble),
            opening: PageId::Home,
            remember: false,
            last: None,
            asked: None,
            small: Small::default(),
            ranking: Ranking::default(),
            face: Face::Hidden,
            small_placed: Placements::default(),
            open_placed: Placements::default(),
            focus: Memory::default(),
            how: How::default(),
            grip: None,
            blurred: false,
            pull: Pull::default(),
            swipe: Swipe::default(),
        })
    }

    /// Takes over which pages show and in what order, from the settings.
    /// The page that is open stays open when it is still among them.
    pub fn set_pages(&mut self, settings: &PageSettings) {
        self.opening = settings.opening();
        self.remember = settings.remember;
        self.last = self.last.or(settings.last.0);
        let open = matches!(self.face, Face::Open | Face::Between)
            .then(|| self.current())
            .flatten();
        if self.book.arrange(settings) {
            self.strip.recount(self.book.order().len());
        } else if open.is_some() {
            return;
        }
        match open.and_then(|page| self.book.index_of(page)) {
            Some(index) => self.strip.jump(index),
            None => self.strip.jump(self.first()),
        }
    }

    /// Takes over from the settings whether the small notch stays on
    /// screen, which the pin on the panel shows.
    pub fn set_pinned(&mut self, mode: Mode) {
        self.pinned = mode == Mode::AlwaysVisible;
    }

    /// Takes over from the settings what the bubbles are filled with.
    pub fn set_bubble(&mut self, bubble: BubbleFill) {
        self.fill = filled(bubble);
    }

    /// The page that was open last, for after a restart.
    pub fn last(&self) -> Option<PageId> {
        self.last
    }

    /// Where the page is that the panel opens on: the one that was open
    /// last, or else the one from the settings. The first one when that
    /// page does not show.
    fn first(&self) -> usize {
        let last = self.last.filter(|_| self.remember);
        self.book
            .index_of(last.unwrap_or(self.opening))
            .unwrap_or(0)
    }

    /// Changes which pages stand in the row and keeps the strip on the
    /// page it is on.
    fn rearrange(&mut self, change: impl FnOnce(&mut Book) -> bool) {
        let current = self.current();
        if change(&mut self.book) {
            self.strip.recount(self.book.order().len());
            let index = current.and_then(|page| self.book.index_of(page));
            self.strip.jump(index.unwrap_or_else(|| self.first()));
        }
    }

    /// Follows the text size setting of Windows: 1.0 for 100%.
    pub fn set_text_scale(&self, factor: f32) {
        self.kit.typesetter().set_text_scale(factor);
    }

    /// The kit the host draws with: its frame says what is on screen,
    /// for a screen reader, and its interaction where the keyboard is.
    pub const fn kit(&self) -> &Kit {
        &self.kit
    }

    /// The text of the field `id`, for a screen reader.
    pub fn text_of<'a>(&'a self, id: Id, cx: &Context<'a>) -> Option<&'a str> {
        self.book.text_of(id, cx)
    }

    /// The pages of the switcher, in order.
    pub fn pages(&self) -> &[PageId] {
        self.book.order()
    }

    /// The canvas was replaced: pictures that were handed to the old one
    /// are let go of, and the frame that comes makes them again.
    pub fn renew(&mut self) {
        self.kit.release();
    }

    /// Whether the press of the main button that is going on is at work on
    /// something: a control is held, something is pulled at or taken
    /// along, or the pages go with the pointer. On the small notch a press
    /// on the notch itself is not: that is for the panel.
    pub fn is_held(&self) -> bool {
        let pressed = self.kit.interaction().pressed();
        match self.face {
            Face::Small => pressed.is_some_and(|id| id != NOTCH),
            Face::Open => pressed.is_some() || self.pull.is_held() || self.strip.is_swiping(),
            Face::Between | Face::Hidden => false,
        }
    }

    /// Where the element `id` stands on the open panel while nothing
    /// slides there, for what the app lays on top of it.
    pub fn settled(&self, id: Id, now: f64) -> Option<Rect> {
        let is_still = self.face == Face::Open && self.strip.is_resting(now);
        let element = is_still.then(|| self.kit.frame().get(id)).flatten()?;
        Some(element.rect)
    }

    /// The page that is open, or that the panel opens on.
    pub fn current(&self) -> Option<PageId> {
        self.book.at(self.strip.current())
    }

    /// Asks for `page`, or for none, before the panel opens. A page asked
    /// for shows also when it has nothing to show, and stays in the row
    /// until the panel closes.
    pub fn open(&mut self, page: Option<PageId>) {
        self.asked = page;
        if let Some(page) = page {
            self.rearrange(|book| book.ask(page));
        }
        let index = page.and_then(|page| self.book.index_of(page));
        self.settle_on(index);
    }

    /// The panel starts to open: the pages that have a use stand in the
    /// row, and it is on the page that was asked for, or the one that was
    /// open last, or the one from the settings, or the first. Call it
    /// before the first frame.
    pub fn arrive(&mut self, cx: &Context<'_>) {
        let asked = self.asked.take();
        self.book.decide(cx, None);
        self.strip.recount(self.book.order().len());
        let index = asked.and_then(|page| self.book.index_of(page));
        self.settle_on(index);
    }

    fn settle_on(&mut self, index: Option<usize>) {
        self.strip.jump(index.unwrap_or_else(|| self.first()));
        self.bubble.reset();
        self.focus.clear();
        if let Some(page) = self.current() {
            self.focus.expect(page);
        }
        self.blurred = false;
    }

    /// The notch is gone from the screen: every page is let go of, and
    /// with it every picture and every layout that was kept.
    pub fn hide(&mut self) {
        self.close_pages();
        self.small.reset();
        self.ranking.reset();
        self.small_placed.clear();
        self.grip = None;
        self.kit.interaction_mut().reset();
        self.kit.release();
        self.face = Face::Hidden;
    }

    /// The panel is no longer open: its pages leave and are dropped, with
    /// what the user left in them.
    fn close_pages(&mut self) {
        self.book.close();
        self.open_placed.clear();
        self.focus.clear();
        self.swipe = Swipe::default();
        self.asked = None;
        self.strip.recount(self.book.order().len());
        self.strip.jump(self.first());
        self.bubble.reset();
    }

    /// What the app has to keep going for what is on screen. Ask after
    /// every frame and after all input, and act on what changed.
    pub fn wants(&self, cx: &Context<'_>) -> Wants {
        let small = Small::wants(&self.ranking.small(cx));
        match self.face {
            Face::Hidden => Wants::NONE,
            Face::Small => small,
            Face::Open => self.open_wants(cx),
            Face::Between => small.and(self.open_wants(cx)),
        }
    }

    fn open_wants(&self, cx: &Context<'_>) -> Wants {
        let wants = self.book.wants(cx);
        if self.blurred {
            wants.without(Want::Keyboard)
        } else if self.has_use_for_keyboard() {
            wants.with(Want::Keyboard)
        } else {
            wants
        }
    }
}
