//! The drawing on the first screen: a screen, the notch coming out of the
//! middle of its top edge and the pointer that fetched it. It adds no
//! element, so screen readers pass it by: the words above say it all.

use crate::geometry::{Point, Rect, Step, Subpath};
use crate::render::{Figure, FillRule, Paint, Result};
use crate::theme::settings_window::{
    ART_HEIGHT, ART_LEAST, ART_LINE, ART_NOTCH, ART_POINTER, ART_RADIUS, ART_WIDTH,
};
use crate::ui::Ui;

/// The outline of the pointer in a box one high, from its tip.
const ARROW: [(f32, f32); 7] = [
    (0.0, 0.0),
    (0.0, 0.82),
    (0.20, 0.64),
    (0.34, 0.95),
    (0.49, 0.88),
    (0.35, 0.58),
    (0.60, 0.56),
];

/// Draws it in the middle of `room`, or not at all where there is too
/// little of it.
pub(super) fn draw(ui: &mut Ui<'_>, room: Rect) -> Result<()> {
    let high = room.height().min(ART_HEIGHT);
    if high < ART_LEAST {
        return Ok(());
    }
    let wide = (high * ART_WIDTH / ART_HEIGHT).min(room.width());
    let screen = ui.snap_rect(Rect::new(
        room.left() + (room.width() - wide) / 2.0,
        room.top() + (room.height() - high) / 2.0,
        wide,
        high,
    ));
    let palette = ui.palette();
    ui.painter().stroke_rounded(
        screen.grown(-ART_LINE / 2.0),
        ART_RADIUS,
        ART_LINE,
        palette.text_tertiary,
    );
    let (notch_wide, notch_high) = (wide * ART_NOTCH.0, high * ART_NOTCH.1);
    // Taller than it shows, so that only its lower corners are round.
    let notch = Rect::new(
        screen.left() + (wide - notch_wide) / 2.0,
        screen.top() - ART_RADIUS,
        notch_wide,
        notch_high + ART_RADIUS,
    );
    let shown = Rect::new(notch.left(), screen.top(), notch_wide, notch_high);
    let painter = ui.painter();
    painter.clip(shown, || {
        painter.fill_rounded(notch, ART_RADIUS, palette.accent_fill);
        Ok(())
    })?;
    pointer(
        ui,
        Point::new(screen.center().x, shown.bottom()),
        high * ART_POINTER,
    )
}

fn pointer(ui: &mut Ui<'_>, tip: Point, size: f32) -> Result<()> {
    let at = |&(x, y): &(f32, f32)| Point::new(tip.x + x * size, tip.y + y * size);
    let start = at(&ARROW[0]);
    let steps: Vec<Step> = ARROW[1..].iter().map(|p| Step::Line(at(p))).collect();
    let color = ui.palette().text_secondary;
    let figure = Figure {
        start,
        steps: &steps,
    };
    let outline = Subpath {
        start,
        steps: &steps,
        closed: true,
    };
    let canvas = ui.painter().canvas();
    canvas.fill_shape(&[figure], FillRule::NonZero, Paint::Solid(color))?;
    canvas.stroke_path(&[outline], ART_LINE / 2.0, color)
}
