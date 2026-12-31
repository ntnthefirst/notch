//! Sets what the tile says in its zone: the label, the figure, the lines
//! under it, and the place of the button.

use super::super::super::layout::{Row, stack};
use super::super::super::text;
use super::{Content, FIGURE, Mark, TILE};
use crate::geometry::{Rect, Size};
use crate::render::Result;
use crate::render::text::TextAlign;
use crate::theme::TextStyle;
use crate::theme::home::{TILE_FIGURE_GAP, TILE_ICON_GAP, TILE_LABEL_GAP, TILE_LINES, TILE_MARK};
use crate::theme::kit::{CONTROL, SPACE};
use crate::theme::typography::{BODY, CAPTION, DISPLAY, HEADLINE, TITLE};
use crate::ui::{Id, Label, Rolling, Tone, Ui};

const LABEL: Id = TILE.child("label");
const RING: Id = TILE.child("ring");

/// The place of the button along the bottom of `zone`, as wide as its
/// label asks and with `beside` left after it, and what is left above.
pub(super) fn button_place(
    ui: &Ui<'_>,
    zone: Rect,
    label: &str,
    beside: f32,
) -> Result<(Rect, Rect)> {
    let (top, row) = zone.split_bottom(CONTROL, SPACE);
    let width = ui.button_width(label)?.min(zone.width() - beside);
    Ok((top, Rect::new(row.left(), row.top(), width, row.height())))
}

/// Label, figure and lines from the top of `area`. When they do not all
/// fit, the small print goes first, then the label, then the name.
pub(super) fn draw_words(
    ui: &mut Ui<'_>,
    area: Rect,
    content: &Content,
    figure: &Rolling,
) -> Result<()> {
    let styles = [DISPLAY, HEADLINE, TITLE, BODY].map(|style| text::name(ui, style).tabular());
    let style = text::fitting(ui, &content.figure, styles, area.width())?;
    let figure_line = text::line(ui, style);
    let mut lines = [Row::NONE, Row::NONE];
    let mut counts = [0, 0];
    for (index, line) in content.lines.iter().enumerate() {
        if let Some((words, is_name)) = line {
            let (style, _) = line_look(ui, *is_name);
            let rank = if *is_name { 2 } else { 4 };
            // A long name is cut to the lines there are, not left out.
            let line = text::line(ui, style);
            let room = area.height() - figure_line - TILE_FIGURE_GAP;
            let most = (room / line).floor().clamp(1.0, TILE_LINES as f32) as u32;
            counts[index] = text::lines(ui, words, style, area.width(), most)?;
            let height = counts[index] as f32 * line;
            let gap = if index == 0 { TILE_FIGURE_GAP } else { 0.0 };
            lines[index] = Row::new(height, gap, rank);
        }
    }
    let label = Row::new(
        text::line(ui, text::frame(ui, CAPTION)).max(TILE_MARK),
        0.0,
        3,
    );
    let figure_row = Row::new(figure_line, TILE_LABEL_GAP, 0);
    let [label, number, first, second] = stack(area, [label, figure_row, lines[0], lines[1]]);
    if let Some(rect) = label {
        draw_label(ui, rect, content)?;
    }
    if let Some(rect) = number {
        ui.number(FIGURE, rect, figure, style, Tone::Primary, TextAlign::Start)?;
    }
    for (index, rect) in [first, second].into_iter().enumerate() {
        let (Some(rect), Some((words, is_name))) = (rect, &content.lines[index]) else {
            continue;
        };
        let (style, tone) = line_look(ui, *is_name);
        let label = Label::new(words)
            .style(style)
            .tone(tone)
            .lines(counts[index])
            .id(TILE.child("line").item(index as u64));
        ui.label(rect, label)?;
    }
    Ok(())
}

/// How a text under the figure is set: the name of the thing, or small
/// print about it.
fn line_look(ui: &Ui<'_>, is_name: bool) -> (TextStyle, Tone) {
    if is_name {
        (text::name(ui, BODY), Tone::Primary)
    } else {
        (text::name(ui, CAPTION), Tone::Secondary)
    }
}

/// The line that says what the tile is about: a small mark and a word.
fn draw_label(ui: &mut Ui<'_>, rect: Rect, content: &Content) -> Result<()> {
    let (mark, words) = rect.split_left(TILE_MARK, TILE_ICON_GAP);
    let square = mark.centered(Size::new(TILE_MARK, TILE_MARK));
    match content.mark {
        Mark::Icon(icon, style, tone) => ui.icon(square, icon, style, tone)?,
        Mark::Ring(done) => ui.progress_ring(RING, square, content.label, Some(done))?,
    }
    let label = Label::new(content.label)
        .style(text::frame(ui, CAPTION))
        .tone(Tone::Secondary)
        .id(LABEL);
    ui.label(words, label)?;
    Ok(())
}
