//! What stands on the buttons, drawn on whole pixels: a line, a square, two
//! squares and a cross.

use crate::geometry::{Point, Rect, Size, Step, Subpath};
use crate::render::Result;
use crate::theme::Color;
use crate::theme::title_bar::{BEHIND, CORNER, GLYPH, LINE};
use crate::ui::Ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Draws `glyph` in the middle of a button.
pub(super) fn draw(ui: &Ui<'_>, glyph: Glyph, button: Rect, color: Color) -> Result<()> {
    let side = ui.snap(GLYPH);
    // Snapped from its corner, so that it is as large everywhere.
    let middle = button.centered(Size::new(side, side));
    let square = Rect::new(ui.snap(middle.left()), ui.snap(middle.top()), side, side);
    let line = ui.snap(LINE).max(ui.hairline());
    let painter = ui.painter();
    match glyph {
        Glyph::Minimize => {
            let top = ui.snap(square.center().y - line / 2.0);
            let rule = Rect::new(square.left(), top, side, line);
            painter.fill_rect(rule, color);
            Ok(())
        }
        Glyph::Maximize => {
            outline(ui, square, line, color);
            Ok(())
        }
        Glyph::Restore => {
            let behind = ui.snap(BEHIND);
            let small = side - behind;
            let front = Rect::new(square.left(), square.top() + behind, small, small);
            outline(ui, front, line, color);
            second(ui, square, behind, line, color)
        }
        Glyph::Close => {
            // The round ends of the lines stay inside the square.
            let inner = square.grown(-line / 2.0);
            let (left, top) = (inner.left(), inner.top());
            let (right, bottom) = (inner.right(), inner.bottom());
            let falling = [Step::Line(Point::new(right, bottom))];
            let rising = [Step::Line(Point::new(right, top))];
            let cross = [
                open(Point::new(left, top), &falling),
                open(Point::new(left, bottom), &rising),
            ];
            painter.canvas().stroke_path(&cross, line, color)
        }
    }
}

const fn open(start: Point, steps: &[Step]) -> Subpath<'_> {
    Subpath {
        start,
        steps,
        closed: false,
    }
}

fn outline(ui: &Ui<'_>, square: Rect, line: f32, color: Color) {
    let inside = square.grown(-line / 2.0);
    ui.painter().stroke_rounded(inside, CORNER, line, color);
}

/// The corner that shows of the square behind the one in front.
fn second(ui: &Ui<'_>, square: Rect, behind: f32, line: f32, color: Color) -> Result<()> {
    let inside = square.grown(-line / 2.0);
    let (top, right) = (inside.top(), inside.right());
    // A quarter of a circle as one curve: its handles reach this far.
    let turn = CORNER + LINE;
    let reach = turn * 0.45;
    let start = Point::new(square.left() + behind + line, top);
    let end = Point::new(right, square.bottom() - behind - line);
    let steps = [
        Step::Line(Point::new(right - turn, top)),
        Step::Curve(
            Point::new(right - reach, top),
            Point::new(right, top + reach),
            Point::new(right, top + turn),
        ),
        Step::Line(end),
    ];
    let canvas = ui.painter().canvas();
    canvas.stroke_path(&[open(start, &steps)], line, color)
}
