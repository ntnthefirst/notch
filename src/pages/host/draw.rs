//! Draws what is on the notch: the small notch, the open panel, and the
//! two over each other while the one grows into the other.

use super::super::context::Context;
use super::super::layout::{band, page_area};
use super::super::page::{group_id, title};
use super::super::shared::{self, Blend, Place};
use super::super::small;
use super::book::Book;
use super::strip::Strip;
use super::switcher::{self, Bubble, Tabs};
use super::{Face, Host, corner};
use crate::geometry::Rect;
use crate::render::{Canvas, Fade, Result};
use crate::settings::appearance::Bubble as BubbleFill;
use crate::theme::bubble::filled;
use crate::theme::kit::SPACE_TIGHT;
use crate::theme::pages::{MARGIN, OPEN_FROM, SLIDE_FADE, SMALL_GONE_AT};
use crate::ui::layout::Insets;
use crate::ui::{Needs, Role, Ui};

/// The notch on its way between small and open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Between {
    /// The body of the small notch and of the open panel, each where it
    /// stands at rest.
    pub small: Rect,
    pub open: Rect,
    /// The body as it is in this frame. Nothing is drawn outside it.
    pub body: Rect,
    /// How far the notch has grown: 0 for small, 1 for open.
    pub progress: f32,
}

/// How much of each view shows at `progress`: the small notch has made
/// way before the open panel is there in full.
fn blend(progress: f32) -> Blend {
    let progress = if progress.is_nan() {
        0.0
    } else {
        progress.clamp(0.0, 1.0)
    };
    Blend {
        progress,
        small: 1.0 - (progress / SMALL_GONE_AT).min(1.0),
        open: ((progress - OPEN_FROM) / (1.0 - OPEN_FROM)).max(0.0),
    }
}

impl Host {
    /// Draws what the small notch shows in `body`, the rectangle of the
    /// small notch on the canvas. The shell is the window's to draw.
    pub fn draw_small(
        &mut self,
        canvas: &Canvas<'_>,
        cx: &Context<'_>,
        body: Rect,
    ) -> Result<Needs> {
        if self.book.is_open() {
            // The panel has shrunk back to the small notch.
            self.close_pages();
        }
        self.face = Face::Small;
        self.ranking.update(cx);
        let showing = self.ranking.small(cx);
        let wake = self.ranking.wake_at(cx);
        let echo = self.small.echo(cx.env.now);
        let Self {
            kit, small_placed, ..
        } = self;
        small_placed.clear();
        let (_, needs) = kit.paint(canvas, &cx.env, |ui| {
            for at in [wake, echo.map(|echo| echo.until)].into_iter().flatten() {
                ui.wake_at(at);
            }
            let mut place = Place::new(body, small_placed, false);
            small::draw(ui, &mut place, cx, showing, echo.map(|echo| echo.sound))
        })?;
        Ok(needs)
    }

    /// Draws the open panel in `body`, the rectangle of the open panel
    /// on the canvas: the band with the page switcher and the page that is
    /// open, or two pages while one slides in.
    pub fn draw_open(
        &mut self,
        canvas: &Canvas<'_>,
        cx: &Context<'_>,
        body: Rect,
    ) -> Result<Needs> {
        self.face = Face::Open;
        self.ranking.update(cx);
        self.prepare_pages(cx, body);
        self.last = self.current().or(self.last);
        let Self {
            kit,
            book,
            strip,
            bubble,
            pinned,
            fill,
            open_placed,
            small_placed,
            ..
        } = self;
        // What the small notch showed may be gone by the time it is back.
        small_placed.clear();
        open_placed.clear();
        let (_, needs) = kit.paint(canvas, &cx.env, |ui| {
            let mut place = Place::new(body, open_placed, false);
            bar(ui, body, cx, Bar::of(book, strip, bubble, (*pinned, *fill)))?;
            pages(ui, &mut place, cx, book, strip)
        })?;
        Ok(needs)
    }

    /// Draws the notch while it grows or shrinks: the small notch fading
    /// out, the open panel fading in, and over both what they share,
    /// travelling from its place in the one to its place in the other.
    pub fn draw_between(
        &mut self,
        canvas: &Canvas<'_>,
        cx: &Context<'_>,
        between: Between,
    ) -> Result<Needs> {
        self.face = Face::Between;
        self.ranking.update(cx);
        let showing = self.ranking.small(cx);
        self.prepare_pages(cx, between.open);
        let blend = blend(between.progress);
        let Self {
            kit,
            book,
            strip,
            bubble,
            pinned,
            fill,
            open_placed,
            small_placed,
            ..
        } = self;
        small_placed.clear();
        open_placed.clear();
        let (_, needs) = kit.paint(canvas, &cx.env, |ui| {
            ui.clipped(between.body, Fade::Horizontal(0.0, 0.0), |ui| {
                let painter = ui.painter();
                painter.translucent(between.small, blend.small, || {
                    let mut place = Place::new(between.small, small_placed, true);
                    small::draw(ui, &mut place, cx, showing, None)
                })?;
                painter.translucent(between.open, blend.open, || {
                    let mut place = Place::new(between.open, open_placed, true);
                    bar(
                        ui,
                        between.open,
                        cx,
                        Bar::of(book, strip, bubble, (*pinned, *fill)),
                    )?;
                    pages(ui, &mut place, cx, book, strip)
                })?;
                for picture in shared::travelling(small_placed, open_placed, blend) {
                    picture.draw(ui)?;
                }
                Ok(())
            })
        })?;
        Ok(needs)
    }

    /// Brings strip, pages and focus in line before the open panel is
    /// drawn in `body`.
    fn prepare_pages(&mut self, cx: &Context<'_>, body: Rect) {
        let now = cx.env.now;
        // Only at rest: a row that changed under a sliding strip would
        // move the pages it slides between.
        if self.strip.is_resting(now) {
            let open = self.current();
            self.rearrange(|book| book.decide(cx, open));
        }
        self.strip.resize(body.width(), self.book.order().len());
        let showing = self.strip.showing(now);
        let pages: Vec<_> = showing
            .into_iter()
            .flatten()
            .filter_map(|index| self.book.at(index))
            .collect();
        self.book.show(&pages, cx);
        if self.strip.is_resting(now) {
            self.arrived();
        }
    }
}

/// What stands in the band along the top of the open panel.
struct Bar<'a> {
    book: &'a Book,
    strip: &'a Strip,
    bubble: &'a mut Bubble,
    pinned: bool,
    /// What its bubbles are filled with.
    fill: BubbleFill,
}

impl<'a> Bar<'a> {
    const fn of(
        book: &'a Book,
        strip: &'a Strip,
        bubble: &'a mut Bubble,
        (pinned, fill): (bool, BubbleFill),
    ) -> Self {
        Self {
            book,
            strip,
            bubble,
            pinned,
            fill,
        }
    }
}

/// Draws the band of the open panel `body`: the switcher in its middle,
/// and the two buttons at its right end. What they say when the pointer
/// rests on them stays on the panel, as far from its sides as the page.
fn bar(ui: &mut Ui<'_>, body: Rect, cx: &Context<'_>, bar: Bar<'_>) -> Result<()> {
    // The kit keeps a tooltip this little bit off the sides by itself.
    let aside = MARGIN - SPACE_TIGHT;
    ui.keep_tooltips_in(body.inset(Insets::new(aside, 0.0, aside, 0.0)));
    let fill = filled(bar.fill, ui.palette().is_light());
    let tabs = Tabs {
        pages: bar.book.order(),
        strip: bar.strip.sample(cx.env.now),
        current: bar.strip.current(),
        lang: cx.lang,
        fill,
    };
    switcher::draw(ui, band(body), tabs, bar.bubble)?;
    let state = corner::State {
        pinned: bar.pinned,
        newer: cx.models.newer_version,
    };
    corner::draw(ui, band(body), state, fill, cx.lang)
}

/// The page the strip rests on, in the open panel that is the area of
/// `place`, or the two it lies between.
fn pages(
    ui: &mut Ui<'_>,
    place: &mut Place<'_>,
    cx: &Context<'_>,
    book: &mut Book,
    strip: &Strip,
) -> Result<()> {
    let body = place.area();
    let now = cx.env.now;
    let at = strip.at(now);
    let area = page_area(body);
    if area.is_empty() {
        return Ok(());
    }
    if strip.is_resting(now) {
        return page(ui, place, cx, book, strip.current(), area);
    }
    ui.animate();
    // Pages slide through the whole panel and fade in its margins. A page
    // at rest stays clear of those, so nothing changes when it sets off.
    let edges = Fade::Horizontal(SLIDE_FADE, SLIDE_FADE);
    ui.clipped(body, edges, |ui| {
        for index in strip.showing(now).into_iter().flatten() {
            let moved = area.moved((index as f32 - at) * body.width(), 0.0);
            page(ui, place, cx, book, index, moved)?;
        }
        Ok(())
    })
}

/// Draws the page at `index` of the order in `area`, as one group that
/// carries its name.
fn page(
    ui: &mut Ui<'_>,
    place: &mut Place<'_>,
    cx: &Context<'_>,
    book: &mut Book,
    index: usize,
    area: Rect,
) -> Result<()> {
    let Some(id) = book.at(index) else {
        return Ok(());
    };
    let Some(page) = book.page(id) else {
        return Ok(());
    };
    let name = title(id).get(cx.lang);
    ui.group(group_id(id), Role::Group, area, name, |ui| {
        page.draw(ui, &mut place.within(area), cx)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_views_are_never_both_there_in_full() {
        assert_eq!((blend(0.0).small, blend(0.0).open), (1.0, 0.0));
        assert_eq!((blend(1.0).small, blend(1.0).open), (0.0, 1.0));
        for step in 0..=20 {
            let blend = blend(step as f32 / 20.0);
            assert!(blend.small + blend.open <= 1.0, "{blend:?}");
            assert!((0.0..=1.0).contains(&blend.small) && (0.0..=1.0).contains(&blend.open));
        }
        assert_eq!(blend(f32::NAN).progress, 0.0);
        assert_eq!(blend(7.0).open, 1.0);
    }
}
