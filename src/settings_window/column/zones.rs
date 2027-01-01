//! A small drawing of the home page with its three places.

use crate::geometry::{Point, Rect, Size};
use crate::icons::Style;
use crate::pages::home::{shares, widget_icon};
use crate::pages::text;
use crate::render::Result;
use crate::render::text::Fit;
use crate::settings::home::{PLACES, Widget};
use crate::theme::kit::{ICON, SPACE_TIGHT};
use crate::theme::settings_window::{ZONES_HEIGHT, ZONES_PAD, ZONES_RADIUS, ZONES_WIDTH};
use crate::theme::typography::CAPTION;
use crate::ui::{Id, Role, Tone, Ui};

/// How high the drawing is under the current text size.
pub(super) fn height(ui: &Ui<'_>) -> f32 {
    ZONES_HEIGHT + text::line(ui, CAPTION) - CAPTION.line
}

/// Draws the page as `places` have it, each as wide as its share. The
/// words are part of the drawing, which has them as its name.
pub(super) fn draw(
    ui: &mut Ui<'_>,
    id: Id,
    rect: Rect,
    places: &[Widget; PLACES],
    names: &[String; PLACES],
) -> Result<()> {
    let width = rect.width().min(ZONES_WIDTH);
    let page = ui.snap_rect(Rect::new(rect.left(), rect.top(), width, rect.height()));
    ui.record(id, Role::Image, page).name(&names.join(", "));
    let palette = ui.palette();
    let (painter, line) = (ui.painter(), ui.hairline());
    painter.fill_rounded(page, ZONES_RADIUS, palette.fill);
    let edge = page.grown(-line / 2.0);
    painter.stroke_rounded(edge, ZONES_RADIUS, line, palette.hairline);
    for (at, (from, share)) in shares(places).into_iter().enumerate() {
        let left = ui.snap(page.left() + from * page.width());
        let zone = Rect::new(left, page.top(), share * page.width(), page.height());
        if at > 0 {
            let inside = page.height() - 2.0 * ZONES_PAD;
            let between = Rect::new(left, page.top() + ZONES_PAD, line, inside);
            painter.fill_rect(between, palette.hairline);
        }
        let words = text::line(ui, CAPTION);
        let stack = Size::new(zone.width() - 2.0 * SPACE_TIGHT, ICON + SPACE_TIGHT + words);
        let (icon, name) = zone.centered(stack).split_top(ICON, SPACE_TIGHT);
        let square = ui.snap_rect(icon.centered(Size::new(ICON, ICON)));
        ui.icon(
            square,
            widget_icon(places[at]),
            Style::Outline,
            Tone::Secondary,
        )?;
        let fit = Fit::lines(name.width(), 1).centered();
        let words = ui.typesetter().layout(&names[at], CAPTION, fit)?;
        let origin = Point::new(ui.snap(name.left()), ui.snap(name.top()));
        painter.text(&words, origin, palette.text_secondary);
    }
    Ok(())
}
