//! The one-colour mark of the app, drawn on the pixels of the display.

use crate::geometry::{Point, Rect, Step};
use crate::render::{Canvas, Figure, FillRule, Paint, Result};
use crate::theme::Color;
use crate::theme::brand::{self, Hanging, MARK_CURVE, MARK_PANEL};
use crate::ui::Ui;

/// Draws the mark so that it fills the square `place`.
pub(super) fn draw(ui: &Ui<'_>, place: Rect, ink: Color) -> Result<()> {
    paint(ui.painter().canvas(), place, ui.env().scale, ink)
}

fn paint(canvas: &Canvas<'_>, place: Rect, scale: f32, ink: Color) -> Result<()> {
    let mark = brand::mark(place.width() * scale);
    let unit = place.width() / mark.side;
    let (top, under) = mark.line;
    let at = |x: f32, y: f32| Point::new(place.left() + x * unit, place.top() + y * unit);
    let line = [
        Step::Line(at(mark.side, top)),
        Step::Line(at(mark.side, under)),
        Step::Line(at(0.0, under)),
    ];
    canvas.fill_path(at(0.0, top), &line, ink)?;
    for (piece, color) in [(mark.panel, ink.faded(MARK_PANEL)), (mark.notch, ink)] {
        let (start, steps) = outline(&piece, under, mark.side, at);
        let figure = Figure {
            start,
            steps: &steps,
        };
        canvas.fill_shape(&[figure], FillRule::NonZero, Paint::Solid(color))?;
    }
    Ok(())
}

/// The outline of a piece: from its line down the left, and up again.
fn outline(
    piece: &Hanging,
    top: f32,
    side: f32,
    at: impl Fn(f32, f32) -> Point,
) -> (Point, [Step; 7]) {
    let Hanging {
        inset,
        bottom,
        corner,
        flare,
    } = *piece;
    let (left, right) = (inset, side - inset);
    // How far from the end of a curve its handles lie.
    let (near, wide) = (corner * (1.0 - MARK_CURVE), flare * (1.0 - MARK_CURVE));
    let steps = [
        Step::Curve(
            at(left - wide, top),
            at(left, top + wide),
            at(left, top + flare),
        ),
        Step::Line(at(left, bottom - corner)),
        Step::Curve(
            at(left, bottom - near),
            at(left + near, bottom),
            at(left + corner, bottom),
        ),
        Step::Line(at(right - corner, bottom)),
        Step::Curve(
            at(right - near, bottom),
            at(right, bottom - near),
            at(right, bottom - corner),
        ),
        Step::Line(at(right, top + flare)),
        Step::Curve(
            at(right, top + wide),
            at(right + wide, top),
            at(right + flare, top),
        ),
    ];
    (at(left - flare, top), steps)
}

#[cfg(test)]
#[cfg(feature = "dev")]
mod tests {
    use super::*;
    use crate::dev::logo::art::Style;
    use crate::dev::logo::raster::raster;
    use crate::dev::offscreen::Offscreen;
    use crate::geometry::Size;
    use crate::theme::brand::{INK_ON_LIGHT, MARKS};

    /// How far a channel may be off: a curve is cut into straight pieces
    /// that depend on how it is written down.
    const SLACK: u8 = 6;

    #[test]
    fn it_is_the_mark_of_the_logo_at_every_size() {
        let offscreen = Offscreen::new().unwrap();
        for side in MARKS.map(|mark| mark.side as u32) {
            let drawing = Style::Mono.drawing(side).unwrap();
            let wanted = raster(&offscreen, &drawing, side, INK_ON_LIGHT).unwrap();
            let whole = Size::new(side as f32, side as f32);
            let target = offscreen.target(whole, 1.0).unwrap();
            let place = Rect::new(0.0, 0.0, whole.width, whole.height);
            target
                .draw(|canvas| paint(canvas, place, 1.0, INK_ON_LIGHT))
                .unwrap();
            let drawn = target.pixels().unwrap();
            for (x, y) in (0..side).flat_map(|y| (0..side).map(move |x| (x, y))) {
                let (a, b) = (drawn.get(x, y).unwrap(), wanted.get(x, y).unwrap());
                let off = a.a.abs_diff(b.a).max(a.r.abs_diff(b.r));
                assert!(off <= SLACK, "{side}: {x},{y}: {a:?} for {b:?}");
            }
        }
    }
}
