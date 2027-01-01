//! Which pages the panel has, and in which order.
//!
//! The file stores the order of all pages and the pages that are switched
//! off. Storing what is off, not what is on, means a page that a later
//! version adds starts switched on for everyone.

use super::section::Stored;
use crate::json::Value;

choices! {
    /// A page of the panel.
    Page;
    Home => "home";
    Calendar => "calendar";
    Media => "media";
    Tray => "tray";
    Clipboard => "clipboard";
    Notes => "notes";
    Calls => "calls";
    Notifications => "notifications";
    Ai => "ai";
    Widgets => "widgets";
    Focus => "focus";
    Mail => "mail";
}

/// The pages named in a list from the settings file. Entries that name no
/// page are skipped, so one bad entry does not cost the whole list.
fn pages_in(value: &Value) -> Option<impl Iterator<Item = Page>> {
    let entries = value.as_array()?;
    Some(
        entries
            .iter()
            .filter_map(|entry| entry.as_str().and_then(Page::from_code)),
    )
}

fn codes_of(pages: &[Page]) -> Value {
    let codes = pages.iter().map(|page| Value::from(page.code()));
    Value::Array(codes.collect())
}

/// Every page exactly once, in the order the panel shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageOrder(Vec<Page>);

impl PageOrder {
    /// Puts `pages` first, in the order given. A page named twice counts
    /// once, and pages that are not named follow in their usual order, so
    /// the result always holds every page.
    pub fn new(pages: impl IntoIterator<Item = Page>) -> Self {
        let mut order = Vec::with_capacity(Page::ALL.len());
        for page in pages.into_iter().chain(Page::ALL.iter().copied()) {
            if !order.contains(&page) {
                order.push(page);
            }
        }
        Self(order)
    }

    pub fn pages(&self) -> &[Page] {
        &self.0
    }
}

impl Default for PageOrder {
    fn default() -> Self {
        Self(Page::ALL.to_vec())
    }
}

impl Stored for PageOrder {
    fn from_json(value: &Value) -> Option<Self> {
        pages_in(value).map(Self::new)
    }

    fn to_json(&self) -> Value {
        codes_of(&self.0)
    }
}

/// A set of pages. Kept in the usual order of the pages, so two sets with
/// the same pages are equal and are written the same way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageSet(Vec<Page>);

impl PageSet {
    pub fn new(pages: impl IntoIterator<Item = Page>) -> Self {
        let mut set = Self::default();
        for page in pages {
            set.set(page, true);
        }
        set
    }

    pub fn contains(&self, page: Page) -> bool {
        self.0.contains(&page)
    }

    /// Puts `page` in the set or takes it out.
    pub fn set(&mut self, page: Page, present: bool) {
        let wanted = |candidate: &Page| {
            if *candidate == page {
                present
            } else {
                self.0.contains(candidate)
            }
        };
        self.0 = Page::ALL.iter().copied().filter(wanted).collect();
    }

    pub fn pages(&self) -> &[Page] {
        &self.0
    }
}

impl Stored for PageSet {
    fn from_json(value: &Value) -> Option<Self> {
        pages_in(value).map(Self::new)
    }

    fn to_json(&self) -> Value {
        codes_of(&self.0)
    }
}

/// The page the panel opens on: the first one that shows, or one the user
/// picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opens(pub Option<Page>);

/// The word in the settings file for the first page that shows.
const FIRST: &str = "first";

impl Stored for Opens {
    fn from_json(value: &Value) -> Option<Self> {
        match value.as_str()? {
            FIRST => Some(Self(None)),
            code => Page::from_code(code).map(|page| Self(Some(page))),
        }
    }

    fn to_json(&self) -> Value {
        Value::from(self.0.map_or(FIRST, Page::code))
    }
}

section! {
    /// Which pages the panel has, and in which order.
    Pages, "pages";
    /// Every page, in the order the panel shows them.
    Order => order: PageOrder = PageOrder::default();
    /// The pages that are switched off.
    Disabled => disabled: PageSet = PageSet::default();
    /// The page the panel opens on.
    Opens => opens: Opens = Opens::default();
    /// Only the pages that have something to show stand in the panel.
    OnlyUseful => only_useful: bool = true;
    /// The panel opens on the page that was open last.
    Remember => remember: bool = true;
    /// Which page that was. Kept by the panel, not chosen by the user.
    Last => last: Opens = Opens::default();
}

impl Pages {
    pub fn is_enabled(&self, page: Page) -> bool {
        !self.disabled.contains(page)
    }

    pub fn set_enabled(&mut self, page: Page, enabled: bool) {
        self.disabled.set(page, !enabled);
    }

    /// The page the panel opens on: the one the user picked while it
    /// shows, the first one otherwise.
    pub fn opening(&self) -> Page {
        let visible = self.visible();
        match self.opens.0 {
            Some(page) if visible.contains(&page) => page,
            _ => visible.first().copied().unwrap_or(Page::Home),
        }
    }

    /// The pages to show, in order. When every page is switched off this
    /// is the home page alone: the panel is never left with nothing.
    pub fn visible(&self) -> Vec<Page> {
        let enabled = |page: &Page| self.is_enabled(*page);
        let visible: Vec<Page> = self.order.pages().iter().copied().filter(enabled).collect();
        if visible.is_empty() {
            vec![Page::Home]
        } else {
            visible
        }
    }
}

#[cfg(test)]
mod tests;
