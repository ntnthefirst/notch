//! The large ring of the home page, with one figure in it: how far a
//! session is, how full the battery is. It stands where the artwork of
//! the music does, so the two look alike beside each other.

use super::super::layout::{Row, stack, stacked_height};
use super::super::text;
use super::card::{label_style, widget_id};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::render::Result;
use crate::settings::home::Widget;
use crate::theme::home::{
    CONTROLS, CONTROLS_GAP, DIAL, DIAL_BESIDE_FROM, DIAL_GAP, DIAL_MARK, DIAL_STROKE,
};
use crate::theme::typography::{BODY, CAPTION, HEADLINE, TITLE};
use crate::ui::{Id, Label, Role, Tone, Ui, Value};

/// What the ring says.
pub(super) struct Dial<'t> {
    pub(super) widget: Widget,
    /// What a screen reader calls the ring.
    pub(super) name: &'t str,
    /// How far it is closed, from 0 to 1, and in which colour.
    pub(super) done: f32,
    pub(super) tone: Tone,
    pub(super) mark: (Icon, Tone),
    pub(super) figure: &'t str,
    /// What it is about, and the small print: under the figure, or beside
    /// the ring where there is room.
    pub(super) title: &'t str,
    pub(super) line: &'t str,
}

/// The element with the figure of `widget`.
pub(super) const fn figure_id(widget: Widget) -> Id {
    widget_id(widget).child("figure")
}

/// Draws the ring at the top of `zone`, and returns the row along the
/// bottom for the controls.
pub(super) fn draw(ui: &mut Ui<'_>, zone: Rect, dial: &Dial<'_>) -> Result<Rect> {
    let (top, row) = zone.split_bottom(CONTROLS, CONTROLS_GAP);
    let side = DIAL.min(top.height()).min(top.width());
    let square = Size::new(side, side);
    if zone.width() < DIAL_BESIDE_FROM {
        ring(ui, top.centered(square), dial, dial.line)?;
        return Ok(row);
    }
    let (left, words) = top.split_left(side, DIAL_GAP);
    ring(ui, left.centered(square), dial, "")?;
    beside(ui, words, dial)?;
    Ok(row)
}

/// The ring itself. `line` is small print inside it.
fn ring(ui: &mut Ui<'_>, rect: Rect, dial: &Dial<'_>, line: &str) -> Result<()> {
    let done = if dial.done.is_finite() {
        dial.done.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let id = widget_id(dial.widget).child("dial");
    ui.record(id, Role::Progress, rect)
        .name(dial.name)
        .value(Value::Range {
            now: done,
            min: 0.0,
            max: 1.0,
            step: 0.0,
        });
    let radius = (rect.width() - DIAL_STROKE) / 2.0;
    if radius <= 0.0 {
        return Ok(());
    }
    let palette = ui.palette();
    let painter = ui.painter();
    let center = rect.center();
    painter.stroke_circle(center, radius, DIAL_STROKE, palette.track_line);
    let color = dial.tone.color(palette);
    painter.arc(center, radius, 0.0, done, DIAL_STROKE, color)?;
    inside(ui, rect, dial, line)
}

/// How wide a circle of `radius` is at `off` from its middle.
fn chord(radius: f32, off: f32) -> f32 {
    2.0 * (radius * radius - off * off).max(0.0).sqrt()
}

/// The sign, the figure and the small print in the middle of the ring.
fn inside(ui: &mut Ui<'_>, ring: Rect, dial: &Dial<'_>, line: &str) -> Result<()> {
    // The largest upright rectangle of words that stays clear of the line.
    let inner = ring.grown(-DIAL_STROKE - DIAL_STROKE);
    let styles = [HEADLINE, TITLE, BODY].map(|style| text::name(ui, style).strong().tabular());
    let style = text::fitting(ui, dial.figure, styles, inner.width())?;
    let small = label_style(ui);
    let last = if line.is_empty() {
        Row::NONE
    } else {
        Row::new(text::line(ui, small), 0.0, 1)
    };
    let rows = [
        Row::new(DIAL_MARK, 0.0, 2),
        Row::new(text::line(ui, style), 0.0, 0),
        last,
    ];
    let height = stacked_height(&stack(inner, rows));
    let block = ui.snap_rect(inner.centered(Size::new(inner.width(), height)));
    let [mark, figure, mut under] = stack(block, rows);
    if let Some(rect) = under {
        // Large print would run into the ring: lower down it is narrower.
        let room = chord(inner.width() / 2.0, rect.bottom() - inner.center().y);
        if text::width(ui, line, small)? > room {
            under = None;
        }
    }
    if let Some(rect) = mark {
        let square = rect.centered(Size::new(DIAL_MARK, DIAL_MARK));
        ui.icon(square, dial.mark.0, Style::Filled, dial.mark.1)?;
    }
    if let Some(rect) = figure {
        let label = Label::new(dial.figure).style(style).centered();
        ui.label(rect, label.id(figure_id(dial.widget)))?;
    }
    if let Some(rect) = under {
        let label = Label::new(line).style(small).tone(Tone::Secondary);
        let id = widget_id(dial.widget).child("line");
        ui.label(rect, label.centered().id(id))?;
    }
    Ok(())
}

/// What it is about, and the small print, together in the middle of the
/// height of the ring.
fn beside(ui: &mut Ui<'_>, words: Rect, dial: &Dial<'_>) -> Result<()> {
    let id = widget_id(dial.widget);
    let (title, small) = (text::name(ui, TITLE), text::name(ui, BODY));
    let last = if dial.line.is_empty() {
        Row::NONE
    } else {
        let lines = text::lines(ui, dial.line, small, words.width(), 2)?;
        Row::new(lines as f32 * text::line(ui, small), 0.0, 1)
    };
    let rows = [Row::new(text::line(ui, title), 0.0, 0), last];
    let height = stacked_height(&stack(words, rows));
    let block = ui.snap_rect(words.centered(Size::new(words.width(), height)));
    let [first, second] = stack(block, rows);
    if let Some(rect) = first {
        ui.label(
            rect,
            Label::new(dial.title).style(title).id(id.child("title")),
        )?;
    }
    if let Some(rect) = second {
        let label = Label::new(dial.line).style(small).tone(Tone::Secondary);
        ui.label(rect, label.lines(2).id(id.child("line")))?;
    }
    Ok(())
}

/// Small print in the middle of the row under the ring.
pub(super) fn under(ui: &mut Ui<'_>, widget: Widget, row: Rect, words: &str) -> Result<()> {
    let style = text::name(ui, CAPTION);
    let line = text::line(ui, style).min(row.height());
    let rect = row.centered(Size::new(row.width(), line));
    let label = Label::new(words).style(style).tone(Tone::Secondary);
    let id = widget_id(widget).child("under");
    ui.label(ui.snap_rect(rect), label.centered().id(id))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_is_widest_in_its_middle_and_ends_at_its_edge() {
        assert_eq!(chord(50.0, 0.0), 100.0);
        assert_eq!(chord(50.0, 30.0), 80.0);
        assert_eq!(chord(50.0, 50.0), 0.0);
        assert_eq!(chord(50.0, 60.0), 0.0);
    }
}
