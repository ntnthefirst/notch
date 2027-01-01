//! What the home page is lent from the settings.

use crate::settings::Settings;
use crate::settings::home::{Layout, PLACES, Widget};
use crate::settings::pages::Page;

/// What the user set that the home page goes by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HomeModel {
    /// The widgets the user chose, from left to right. `None` while the
    /// page chooses for itself.
    pub fixed: Option<[Widget; PLACES]>,
    /// The pages that are switched off, one bit for each in the order of
    /// [`Page::ALL`]. Nothing leads to those.
    off: u32,
}

impl HomeModel {
    /// The same with `page` switched off.
    #[must_use]
    pub fn without(self, page: Page) -> Self {
        Self {
            off: self.off | bit(page),
            ..self
        }
    }

    /// Whether `page` is there to go to.
    pub fn leads_to(&self, page: Page) -> bool {
        self.off & bit(page) == 0
    }
}

impl From<&Settings> for HomeModel {
    fn from(settings: &Settings) -> Self {
        let home = &settings.home;
        let model = Self {
            fixed: (home.layout == Layout::Fixed).then(|| home.places()),
            off: 0,
        };
        let pages = Page::ALL.iter().copied();
        pages
            .filter(|page| !settings.pages.is_enabled(*page))
            .fold(model, Self::without)
    }
}

fn bit(page: Page) -> u32 {
    Page::ALL
        .iter()
        .position(|other| *other == page)
        .map_or(0, |at| 1 << at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_only_count_while_the_layout_is_fixed() {
        let mut settings = Settings::default();
        settings.home.put(0, Widget::Notes);
        assert_eq!(HomeModel::from(&settings), HomeModel::default());
        settings.home.layout = Layout::Fixed;
        assert_eq!(
            HomeModel::from(&settings).fixed,
            Some([Widget::Notes, Widget::Calendar, Widget::Now])
        );
    }

    #[test]
    fn nothing_leads_to_a_page_that_is_off() {
        let mut settings = Settings::default();
        settings.pages.set_enabled(Page::Notes, false);
        let model = HomeModel::from(&settings);
        for page in Page::ALL {
            assert_eq!(model.leads_to(*page), *page != Page::Notes, "{page:?}");
        }
    }
}
