//! Finds the room for a column of blocks and draws it. Every height comes
//! from the text as it will be set, so large text makes rows higher and
//! moves a control below its words when the two no longer fit side by side.

mod controls;
mod zones;

use super::block::{Below, Block, Lead, Line};
use super::fields::Fields;
use crate::geometry::{Point, Rect};
use crate::pages::text;
use crate::render::Result;
use crate::theme::calendar::colour_on;
use crate::theme::kit::{CONTROL, ICON_BUTTON, RADIUS_ROW, SPACE, SPACE_TIGHT};
use crate::theme::settings_window::{
    CARD_PAD, CONTROL_GAP, DOT, FIELD_HEIGHT, GROUP_GAP, HEAD_GAP, NOTE_LINES, PROGRESS_HEIGHT,
    ROW_MIN, ROW_PAD, SWATCH, TITLE_LINES, WORDS_GAP, WORDS_MIN,
};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::{Label, Tone, Ui};

/// The room of one row.
struct Room {
    /// Where the words start, counted from the left of the card.
    lead: f32,
    words: f32,
    title: f32,
    note: f32,
    control: (f32, f32),
    /// The control goes below the words.
    stacked: bool,
    height: f32,
}

fn room(ui: &Ui<'_>, line: &Line, width: f32) -> Result<Room> {
    let lead = match line.lead {
        Lead::None => 0.0,
        Lead::Dot(_) => DOT + SPACE,
        Lead::Handle { .. } => ICON_BUTTON + SPACE_TIGHT,
    };
    let inner = width - 2.0 * CARD_PAD - lead;
    let wanted = controls::width(ui, &line.control, inner)?;
    let stacked = wanted > 0.0 && inner - wanted - CONTROL_GAP < WORDS_MIN.min(inner);
    let words = if stacked || wanted == 0.0 {
        inner
    } else {
        inner - wanted - CONTROL_GAP
    };
    let high = |text: &str, style, most| -> Result<f32> {
        if text.is_empty() {
            return Ok(0.0);
        }
        Ok(text::lines(ui, text, style, words, most)? as f32 * text::line(ui, style))
    };
    let title = high(&line.title, BODY, TITLE_LINES)?;
    let note = high(&line.note, CAPTION, NOTE_LINES)?;
    let control = (
        wanted,
        controls::height(ui, &line.control, if stacked { inner } else { wanted })?,
    );
    let mut said = title + note;
    if title > 0.0 && note > 0.0 {
        said += WORDS_GAP;
    }
    let mut top = if stacked {
        let gap = if said > 0.0 { SPACE } else { 0.0 };
        said + gap + control.1
    } else {
        said.max(control.1)
    };
    top = top.max(ROW_MIN - 2.0 * ROW_PAD);
    let below: f32 = line
        .below
        .iter()
        .map(|below| SPACE + high_of(ui, below))
        .sum();
    Ok(Room {
        lead,
        words,
        title,
        note,
        control,
        stacked,
        height: top + below + 2.0 * ROW_PAD,
    })
}

fn high_of(ui: &Ui<'_>, below: &Below) -> f32 {
    match below {
        Below::Field { .. } => FIELD_HEIGHT.max(text::line(ui, BODY) + SPACE),
        Below::Progress { .. } => PROGRESS_HEIGHT,
        Below::Swatches { .. } | Below::Bubbles { .. } => SWATCH,
        Below::Zones { .. } => zones::height(ui),
    }
}

/// The height of every block, with the free space above it.
fn measure(ui: &Ui<'_>, blocks: &[Block], width: f32) -> Result<Vec<(f32, f32)>> {
    let mut sizes = Vec::with_capacity(blocks.len());
    let mut before: Option<&Block> = None;
    for block in blocks {
        let size = match block {
            Block::Head(_) => (gap_over(before), text::line(ui, CAPTION.strong())),
            Block::Line(line) => {
                let gap = match before {
                    Some(Block::Line(_)) => 0.0,
                    Some(Block::Head(_)) => HEAD_GAP,
                    _ => gap_over(before),
                };
                (gap, room(ui, line, width)?.height)
            }
            Block::Text { text, .. } => {
                let lines = text::lines(ui, text, CAPTION, width, NOTE_LINES)?;
                (gap_over(before), lines as f32 * text::line(ui, CAPTION))
            }
        };
        sizes.push(size);
        before = Some(block);
    }
    Ok(sizes)
}

fn gap_over(before: Option<&Block>) -> f32 {
    if before.is_some() { GROUP_GAP } else { 0.0 }
}

/// How high the whole column is.
pub(super) fn height(ui: &Ui<'_>, blocks: &[Block], width: f32) -> Result<f32> {
    let sizes = measure(ui, blocks, width)?;
    Ok(sizes.iter().map(|(gap, high)| gap + high).sum())
}

/// Draws the column from the top of `area`, as wide as it is.
pub(super) fn draw(ui: &mut Ui<'_>, blocks: &[Block], area: Rect, fields: &Fields) -> Result<()> {
    let sizes = measure(ui, blocks, area.width())?;
    let mut top = area.top();
    let mut places = Vec::with_capacity(blocks.len());
    for (gap, high) in &sizes {
        top += gap;
        places.push(Rect::new(area.left(), top, area.width(), *high));
        top += high;
    }
    for (index, block) in blocks.iter().enumerate() {
        let place = places[index];
        match block {
            Block::Head(title) => {
                let label = Label::new(title)
                    .style(CAPTION.strong())
                    .tone(Tone::Tertiary);
                ui.label(place, label)?;
            }
            Block::Line(line) => {
                if !matches!(
                    index.checked_sub(1).map(|at| &blocks[at]),
                    Some(Block::Line(_))
                ) {
                    card(ui, &blocks[index..], &places[index..]);
                } else {
                    separator(ui, place);
                }
                row(ui, line, place, fields)?;
            }
            Block::Text { key, text, tone } => {
                let label = Label::new(text)
                    .style(CAPTION)
                    .tone(*tone)
                    .lines(NOTE_LINES)
                    .id(*key);
                ui.label(place, label)?;
            }
        }
    }
    Ok(())
}

/// The surface under the rows that start at the first of `blocks`.
fn card(ui: &mut Ui<'_>, blocks: &[Block], places: &[Rect]) {
    let rows = blocks
        .iter()
        .take_while(|block| matches!(block, Block::Line(_)))
        .count();
    let (Some(first), Some(last)) = (places.first(), places.get(rows.saturating_sub(1))) else {
        return;
    };
    let rect = ui.snap_rect(first.union(last));
    let palette = ui.palette();
    ui.painter().fill_rounded(rect, RADIUS_ROW, palette.surface);
    let width = ui.hairline();
    ui.painter()
        .stroke_rounded(rect.grown(-width / 2.0), RADIUS_ROW, width, palette.rim);
}

fn separator(ui: &mut Ui<'_>, place: Rect) {
    let line = ui.hairline();
    let rule = Rect::new(
        place.left() + CARD_PAD,
        ui.snap(place.top()),
        place.width() - 2.0 * CARD_PAD,
        line,
    );
    ui.painter().fill_rect(rule, ui.palette().hairline);
}

fn row(ui: &mut Ui<'_>, line: &Line, place: Rect, fields: &Fields) -> Result<()> {
    let room = room(ui, line, place.width())?;
    let inner = Rect::new(
        place.left() + CARD_PAD,
        place.top() + ROW_PAD,
        place.width() - 2.0 * CARD_PAD,
        place.height() - 2.0 * ROW_PAD,
    );
    let below: f32 = line
        .below
        .iter()
        .map(|below| SPACE + high_of(ui, below))
        .sum();
    let top = Rect::new(
        inner.left(),
        inner.top(),
        inner.width(),
        inner.height() - below,
    );
    let gap = if room.title > 0.0 && room.note > 0.0 {
        WORDS_GAP
    } else {
        0.0
    };
    let said = room.title + gap + room.note;
    let left = top.left() + room.lead;
    let words_top = if room.stacked {
        top.top()
    } else {
        top.top() + (top.height() - said) / 2.0
    };
    // A dot or a handle stands beside the title, unless the row is one
    // line high.
    let beside = if room.stacked || room.note > 0.0 {
        let high = text::line(ui, BODY);
        Rect::new(top.left(), words_top, room.lead, high)
    } else {
        Rect::new(top.left(), top.top(), room.lead, top.height())
    };
    lead(ui, &line.lead, beside)?;
    words(ui, line, &room, Point::new(left, words_top))?;
    let (wide, high) = room.control;
    if wide > 0.0 {
        let rect = if room.stacked {
            let under = if said > 0.0 { said + SPACE } else { 0.0 };
            Rect::new(left, top.top() + under, top.right() - left, high)
        } else {
            let middle = top.top() + (top.height() - high) / 2.0;
            Rect::new(top.right() - wide, middle, wide, high)
        };
        controls::draw(ui, &line.control, rect, &line.title)?;
    }
    let under = Point::new(left, top.bottom() + SPACE);
    hanging(ui, line, under, inner.right(), fields)
}

/// What stands under a row, from `at` to `right`.
fn hanging(ui: &mut Ui<'_>, line: &Line, at: Point, right: f32, fields: &Fields) -> Result<()> {
    let mut under = at.y;
    for below in &line.below {
        let high = high_of(ui, below);
        let rect = Rect::new(at.x, under, right - at.x, high);
        controls::below(ui, below, rect, fields)?;
        under += high + SPACE;
    }
    Ok(())
}

/// The title of a row and, under it, its explanation.
fn words(ui: &mut Ui<'_>, line: &Line, room: &Room, at: Point) -> Result<()> {
    let gap = if room.title > 0.0 && room.note > 0.0 {
        WORDS_GAP
    } else {
        0.0
    };
    if room.title > 0.0 {
        let rect = Rect::new(at.x, at.y, room.words, room.title);
        let label = Label::new(&line.title)
            .lines(TITLE_LINES)
            .id(line.key.child("title"));
        ui.label(rect, label)?;
    }
    if room.note > 0.0 {
        let rect = Rect::new(at.x, at.y + room.title + gap, room.words, room.note);
        let label = Label::new(&line.note)
            .style(CAPTION)
            .tone(line.note_tone)
            .lines(NOTE_LINES)
            .id(line.key.child("note"));
        ui.label(rect, label)?;
    }
    Ok(())
}

fn lead(ui: &mut Ui<'_>, lead: &Lead, room: Rect) -> Result<()> {
    match lead {
        Lead::None => Ok(()),
        Lead::Dot(colour) => {
            let top = room.top() + (room.height() - DOT) / 2.0;
            let dot = Rect::new(room.left(), top, DOT, DOT);
            let color = colour_on(ui.palette(), *colour);
            ui.painter().fill_rounded(dot, DOT / 2.0, color);
            Ok(())
        }
        Lead::Handle { id, name } => {
            let top = room.top() + (room.height() - CONTROL) / 2.0;
            let rect = Rect::new(room.left(), top, ICON_BUTTON, CONTROL);
            controls::handle(ui, *id, rect, name)
        }
    }
}
