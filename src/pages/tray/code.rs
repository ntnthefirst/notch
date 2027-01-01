//! The code a phone scans.

use crate::geometry::Rect;
use crate::qr::{Matrix, QUIET_ZONE};
use crate::theme::tray_page::{CODE_INK, CODE_PAPER, CODE_RADIUS};
use crate::ui::{Id, Role, Ui};

/// How many pixels a module of a code of `size` modules gets on a card of
/// `side` pixels, with the light border a camera needs left free. A whole
/// number, so that every module is as large as the next.
fn module_pixels(side: f32, size: usize) -> f32 {
    (side / (size + 2 * QUIET_ZONE) as f32).floor().max(1.0)
}

/// Draws `matrix` on a white card that fills `card`.
pub(super) fn draw(ui: &mut Ui<'_>, id: Id, card: Rect, matrix: &Matrix, name: &str) {
    let card = ui.snap_rect(card);
    ui.record(id, Role::Image, card).name(name);
    let scale = ui.env().scale;
    let painter = ui.painter();
    painter.fill_rounded(card, CODE_RADIUS, CODE_PAPER);
    // White paper needs an edge on a light panel.
    let line = ui.hairline();
    let edge = card.grown(-line / 2.0);
    painter.stroke_rounded(edge, CODE_RADIUS - line / 2.0, line, ui.palette().rim);
    let size = matrix.size();
    let module = module_pixels(card.width() * scale, size) / scale;
    let span = module * size as f32;
    let left = ui.snap(card.left() + (card.width() - span) / 2.0);
    let top = ui.snap(card.top() + (card.height() - span) / 2.0);
    for y in 0..size {
        // Dark modules side by side are one bar: far fewer to draw, and
        // no seams between them.
        let mut x = 0;
        while x < size {
            let start = x;
            while x < size && matrix.is_dark(x, y) {
                x += 1;
            }
            if x > start {
                let bar = Rect::new(
                    left + start as f32 * module,
                    top + y as f32 * module,
                    (x - start) as f32 * module,
                    module,
                );
                painter.fill_rect(bar, CODE_INK);
            }
            x += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::tray_page::CODE;

    #[test]
    fn a_module_is_whole_pixels_and_leaves_the_border_free() {
        // The code of a link on a home network, at the common scalings.
        for (scale, pixels) in [(1.0, 4.0), (1.25, 5.0), (1.5, 6.0), (2.0, 8.0)] {
            assert_eq!(module_pixels(CODE * scale, 29), pixels, "{scale}");
        }
        assert_eq!(module_pixels(10.0, 177), 1.0);
    }
}
