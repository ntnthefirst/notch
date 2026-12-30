//! The page switcher: a quiet row of icons in the band along the top of
//! the open panel. The page that is open has the filled icon on a soft
//! mark, and the mark follows the strip while pages are swiped.

use super::super::page::{PageId, icon, title};
use crate::geometry::{Rect, Size};
use crate::icons::{self, Style};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::kit::{ICON, RIM_PX};
use crate::theme::pages::{TAB, TAB_GAP, TAB_RADIUS};
use crate::ui::layout::pixels;
use crate::ui::{Id, Role, Ui};

pub(super) const SWITCHER: Id = Id::new("page-switcher");

/// The tab of `page`.
pub(super) const fn tab_id(page: PageId) -> Id {
    SWITCHER.child(page.code())
}

/// The page whose tab `id` is.
pub(super) fn page_of(id: Id, pages: &[PageId]) -> Option<PageId> {
    pages.iter().copied().find(|page| tab_id(*page) == id)
}

/// The row of `count` tabs in the middle of `band`.
pub(super) fn row(band: Rect, count: usize) -> Rect {
    let count = count as f32;
    let width = count * TAB + (count - 1.0).max(0.0) * TAB_GAP;
    band.centered(Size::new(width, TAB))
}

/// Draws the tabs of `pages` in `band`. `at` is where the strip is, in
/// pages, and `current` the page it rests on or travels to. With one
/// page there is nothing to switch, and nothing is drawn.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    band: Rect,
    pages: &[PageId],
    at: f32,
    current: usize,
    lang: Lang,
) -> Result<()> {
    if pages.len() < 2 {
        return Ok(());
    }
    let row = ui.snap_rect(row(band, pages.len()));
    let step = TAB + TAB_GAP;
    ui.group(
        SWITCHER,
        Role::TabList,
        row,
        Text::PageSwitcher.get(lang),
        |ui| {
            let last = (pages.len() - 1) as f32;
            let at = at.clamp(0.0, last);
            let left = row.left() + at * step;
            let mark = Rect::new(left, row.top(), TAB, TAB);
            piece(ui, mark, 1.0);
            for (index, page) in pages.iter().enumerate() {
                let rect = Rect::new(row.left() + index as f32 * step, row.top(), TAB, TAB);
                tab(
                    ui,
                    rect,
                    *page,
                    (index, pages.len()),
                    index == current,
                    covered(at, index),
                    lang,
                )?;
            }
            Ok(())
        },
    )
}

/// The soft piece behind a tab, from not there to there in full. The line
/// around it is what tells it apart in a contrast theme, where its surface
/// has the colour of the shell.
fn piece(ui: &Ui<'_>, rect: Rect, strength: f32) {
    if strength <= 0.0 {
        return;
    }
    let palette = ui.palette();
    let painter = ui.painter();
    painter.fill_rounded(rect, TAB_RADIUS, palette.fill.faded(strength));
    let line = pixels(RIM_PX, ui.env().scale);
    let inside = rect.grown(-line / 2.0);
    let rim = palette.rim.faded(strength);
    painter.stroke_rounded(inside, TAB_RADIUS - line / 2.0, line, rim);
}

/// How far the mark lies behind the tab at `index` while the strip is at
/// `at`.
fn covered(at: f32, index: usize) -> f32 {
    (1.0 - (at - index as f32).abs()).max(0.0)
}

/// One tab: the icon of its page, quiet until the pointer is on it or the
/// mark is behind it. `on` is how far the mark is there, so that the icon
/// fills under the finger and not only once the swipe is over. Its name is
/// its tooltip.
fn tab(
    ui: &mut Ui<'_>,
    rect: Rect,
    page: PageId,
    (index, count): (usize, usize),
    selected: bool,
    on: f32,
    lang: Lang,
) -> Result<()> {
    let id = tab_id(page);
    let name = title(page).get(lang);
    ui.record(id, Role::Tab, rect)
        .name(name)
        .detail(name)
        .selected(selected)
        .position(index, count);
    let levels = ui.levels(id, selected);
    let palette = ui.palette();
    piece(ui, rect, levels.hover.max(levels.press) * (1.0 - on));
    let ink = palette
        .text_tertiary
        .mix(palette.text, on.max(levels.hover));
    let square = rect.centered(Size::new(ICON, ICON));
    // The outline makes way for the filled drawing.
    for (style, share) in [(Style::Outline, 1.0 - on), (Style::Filled, on)] {
        if share > 0.0 {
            icons::paint(
                ui.painter().canvas(),
                icon(page),
                square,
                ink.faded(share),
                style,
            )?;
        }
    }
    // Tabs lie close together: the ring stays inside its own.
    ui.focus_ring(rect, TAB_RADIUS, levels.focus, true);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::pages::{BAND, TABS_MAX};
    use crate::theme::shell::OPEN_WIDTH;

    const BAND_RECT: Rect = Rect::new(0.0, 0.0, OPEN_WIDTH, BAND);

    #[test]
    fn the_row_stands_in_the_middle_of_the_band_on_whole_pixels() {
        for count in 1..=TABS_MAX {
            let row = row(BAND_RECT, count);
            assert_eq!(row.center(), BAND_RECT.center(), "{count} tabs");
            assert_eq!(row.left().fract(), 0.0, "{count} tabs");
            assert!(row.left() >= 0.0 && row.right() <= OPEN_WIDTH);
            assert_eq!(row.height(), TAB);
        }
    }

    #[test]
    fn the_icons_fill_as_the_mark_passes_behind_them() {
        assert_eq!([0, 1, 2].map(|tab| covered(0.0, tab)), [1.0, 0.0, 0.0]);
        assert_eq!([0, 1, 2].map(|tab| covered(1.25, tab)), [0.0, 0.75, 0.25]);
    }

    #[test]
    fn every_page_has_a_tab_of_its_own() {
        let pages = PageId::ALL;
        for (index, page) in pages.iter().enumerate() {
            assert_eq!(page_of(tab_id(*page), pages), Some(*page));
            for other in &pages[index + 1..] {
                assert_ne!(tab_id(*page), tab_id(*other));
            }
        }
        assert_eq!(page_of(SWITCHER, pages), None);
        assert_eq!(page_of(tab_id(PageId::Notes), &[PageId::Home]), None);
    }
}
