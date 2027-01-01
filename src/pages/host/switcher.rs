//! The page switcher: a row of icons in the band along the top of the
//! open panel, and one bubble, in a colour or of glass. The bubble rests behind the page
//! that is open, flows to the tab under the pointer and back, and follows
//! the strip while pages are swiped. The page that is open keeps its
//! filled, white icon wherever the bubble is.

mod bubble;

use super::super::page::{PageId, icon, title};
use crate::geometry::{Rect, Size};
use crate::icons::{self, Icon, Style};
use crate::motion::Sample;
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::Color;
use crate::theme::bubble::Filled;
use crate::theme::kit::ICON;
use crate::theme::pages::{
    BUBBLE_HEIGHT, BUBBLE_SQUEEZE, BUBBLE_WIDTH, ICON_LIFT, TAB, TAB_GAP, TAB_STEP,
};
use crate::ui::{Id, Levels, Role, Ui};
use bubble::{Lead, Shown, covered, middle, shape};

pub(super) use bubble::{Bubble, size_of};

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

/// What the pointer hits for the tab or the button in `rect`.
pub(super) fn reach(rect: Rect) -> Rect {
    rect.centered(Size::new(rect.width() + TAB_GAP, rect.height()))
}

/// The pages of the switcher in one frame.
#[derive(Clone, Copy)]
pub(super) struct Tabs<'a> {
    pub(super) pages: &'a [PageId],
    /// Where the strip is, in pages.
    pub(super) strip: Sample,
    /// The page it rests on or travels to.
    pub(super) current: usize,
    pub(super) lang: Lang,
    /// What the bubble is filled with. `None` is glass.
    pub(super) fill: Option<Filled>,
}

/// Draws the tabs in `band`. With one page there is nothing to switch,
/// and nothing is drawn.
pub(super) fn draw(ui: &mut Ui<'_>, band: Rect, tabs: Tabs<'_>, bubble: &mut Bubble) -> Result<()> {
    let count = tabs.pages.len();
    if count < 2 {
        bubble.reset();
        return Ok(());
    }
    let row = ui.snap_rect(row(band, count));
    let name = Text::PageSwitcher.get(tabs.lang);
    ui.group(SWITCHER, Role::TabList, reach(row), name, |ui| {
        let first = Rect::new(row.left(), row.top(), TAB, TAB);
        let levels = record(ui, first, tabs);
        let hovered = tabs
            .pages
            .iter()
            .position(|page| ui.pointing(tab_id(*page)).hovered);
        let lead = Lead {
            pages: tabs.pages,
            strip: tabs.strip,
            current: tabs.current,
            hovered,
        };
        let (now, pace) = (ui.env().now, ui.env().pace);
        let shown = bubble.follow(lead, now, pace);
        if shown.moving {
            ui.animate();
        }
        let held = levels
            .iter()
            .fold(0.0_f32, |held, levels| held.max(levels.press));
        let row = Row {
            first,
            tabs,
            shown,
            held,
        };
        row.draw(ui, &levels)?;
        for (index, levels) in levels.iter().enumerate() {
            ring(ui, row.tab(index), BUBBLE_WIDTH, levels.focus);
        }
        Ok(())
    })
}

/// The icons and the bubble of one frame.
struct Row<'a> {
    /// The tab at the left end.
    first: Rect,
    tabs: Tabs<'a>,
    shown: Shown,
    /// How far the tab under the pointer is held down.
    held: f32,
}

impl Row<'_> {
    fn tab(&self, index: usize) -> Rect {
        self.first.moved(index as f32 * TAB_STEP, 0.0)
    }

    /// Glass lies under the icons. A colour hides them, and they come back
    /// on it in the colour that reads there: an icon that lies half on the
    /// bubble changes colour along its edge.
    fn draw(&self, ui: &Ui<'_>, levels: &[Levels]) -> Result<()> {
        let fill = self.tabs.fill.filter(|_| colours_bubbles(ui));
        let Some(fill) = fill else {
            self.bubble(ui)?;
            return self.icons(ui, levels, None);
        };
        self.icons(ui, levels, None)?;
        self.bubble(ui)?;
        let on = self.place(ui);
        let size = self.size();
        let on = on.centered(Size::new(on.width() * size, on.height() * size));
        let ink = fill.ink.faded(self.shown.grown.clamp(0.0, 1.0));
        ui.painter().clip(on, || self.icons(ui, levels, Some(ink)))
    }

    /// Draws every icon in `ink`, or in that of the band.
    fn icons(&self, ui: &Ui<'_>, levels: &[Levels], ink: Option<Color>) -> Result<()> {
        let last = self.tabs.pages.len().saturating_sub(1) as f32;
        let strip = self.tabs.strip.value.clamp(0.0, last);
        for (index, (page, levels)) in self.tabs.pages.iter().zip(levels).enumerate() {
            let on = covered(strip, index);
            let under = covered(self.shown.at.value, index);
            let ink = ink.unwrap_or_else(|| quiet(ui, on.max(under).max(levels.hover)));
            let lifted = under * levels.hover;
            glyph(ui, icon(*page), self.tab(index), ink, on, lifted)?;
        }
        Ok(())
    }

    /// Where the bubble is. At rest its edge lies on whole pixels.
    fn place(&self, ui: &Ui<'_>) -> Rect {
        let at = self.shown.at;
        let tab = Rect {
            origin: middle(self.first, at.value),
            size: Size::new(0.0, 0.0),
        };
        let rect = shape(tab, at.velocity);
        if self.shown.moving || at.velocity != 0.0 {
            rect
        } else {
            ui.snap_rect(rect)
        }
    }

    /// Its size: smaller while it comes up and while its tab is held down.
    fn size(&self) -> f32 {
        size_of(self.shown.grown) * squeezed(self.held)
    }

    fn bubble(&self, ui: &Ui<'_>) -> Result<()> {
        let rect = self.place(ui);
        let fill = self.tabs.fill.map(|fill| fill.fill);
        ui.painter().scaled(rect.center(), self.size(), || {
            ui.bubble(rect, self.shown.grown.clamp(0.0, 1.0), fill)
        })
    }
}

/// Records every tab, the first of which is in `first`, and returns how
/// far each is into its states. Its name is its tooltip.
fn record(ui: &mut Ui<'_>, first: Rect, tabs: Tabs<'_>) -> Vec<Levels> {
    let count = tabs.pages.len();
    let mut levels = Vec::with_capacity(count);
    for (index, page) in tabs.pages.iter().enumerate() {
        let id = tab_id(*page);
        let name = title(*page).get(tabs.lang);
        let selected = index == tabs.current;
        ui.record(
            id,
            Role::Tab,
            reach(first.moved(index as f32 * TAB_STEP, 0.0)),
        )
        .name(name)
        .detail(name)
        .selected(selected)
        .position(index, count);
        levels.push(ui.levels(id, selected));
    }
    levels
}

/// The size of a bubble that is held down for `held`.
pub(super) fn squeezed(held: f32) -> f32 {
    1.0 - (1.0 - BUBBLE_SQUEEZE) * held
}

/// Whether bubbles have a colour here. A contrast theme outlines them.
fn colours_bubbles(ui: &Ui<'_>) -> bool {
    ui.palette().ink_active.is_none()
}

/// The colour of an icon in the band: quiet, and white for as far as it is
/// `lit`.
fn quiet(ui: &Ui<'_>, lit: f32) -> Color {
    let palette = ui.palette();
    palette.text_tertiary.mix(palette.text, lit.clamp(0.0, 1.0))
}

/// The same for an icon that a bubble of `fill` comes up `under`: as far
/// as it is there, the icon has the colour that reads on it.
pub(super) fn ink(ui: &Ui<'_>, lit: f32, under: f32, fill: Option<Filled>) -> Color {
    let ink = quiet(ui, lit);
    match fill {
        Some(fill) if colours_bubbles(ui) => ink.mix(fill.ink, under.clamp(0.0, 1.0)),
        _ => ink,
    }
}

/// Draws `icon` in the middle of `rect`: filled for as far as it is `on`,
/// so that it fills under the finger and not only once a swipe is over,
/// and larger for as far as it is `lifted`.
pub(super) fn glyph(
    ui: &Ui<'_>,
    icon: Icon,
    rect: Rect,
    ink: Color,
    on: f32,
    lifted: f32,
) -> Result<()> {
    let square = rect.centered(Size::new(ICON, ICON));
    let size = 1.0 + (ICON_LIFT - 1.0) * lifted.clamp(0.0, 1.0);
    let painter = ui.painter();
    painter.scaled(rect.center(), size, || {
        // The outline makes way for the filled drawing.
        for (style, share) in [(Style::Outline, 1.0 - on), (Style::Filled, on)] {
            if share > 0.0 {
                icons::paint(
                    painter.canvas(),
                    icon,
                    square,
                    ink.faded(share.min(1.0)),
                    style,
                )?;
            }
        }
        Ok(())
    })
}

/// Draws the focus ring along the inside of the bubble that would lie
/// behind the tab or the button in `rect`.
pub(super) fn ring(ui: &Ui<'_>, rect: Rect, width: f32, level: f32) {
    let rect = ui.snap_rect(rect.centered(Size::new(width, BUBBLE_HEIGHT)));
    ui.focus_ring(rect, rect.height() / 2.0, level, true);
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
    fn there_is_no_gap_between_what_two_tabs_take() {
        let first = Rect::new(100.0, 4.0, TAB, TAB);
        let next = first.moved(TAB_STEP, 0.0);
        assert_eq!(reach(first).right(), reach(next).left());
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
