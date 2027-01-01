//! What both views of the page share: small print, buttons side by side
//! and lengths of time in words.

use super::super::context::Context;
use super::super::text;
use crate::appicons::{self, Tile};
use crate::geometry::{Rect, Size};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::TextStyle;
use crate::theme::clock::{MINUTE_MS, SECOND_MS};
use crate::theme::focus::{APP_TILE, BUTTON_GAP, NOTE_LINES};
use crate::theme::typography::CAPTION;
use crate::ui::{Button, Id, Label, Tone, Ui};

/// A length of time to the minute: "45 min", "2 u", "1 u 30 min".
pub(in crate::pages) fn duration(lang: Lang, ms: u64) -> String {
    let minutes = ms / MINUTE_MS;
    let (hours, rest) = (minutes / 60, minutes % 60);
    let minute = Text::UnitMinutes.get(lang);
    let hour = Text::UnitHours.get(lang);
    match (hours, rest) {
        (0, _) => format!("{rest} {minute}"),
        (_, 0) => format!("{hours} {hour}"),
        _ => format!("{hours} {hour} {rest} {minute}"),
    }
}

/// Asks for a frame when a figure that counts down to the second turns.
pub(in crate::pages) fn wake_next_second(ui: &mut Ui<'_>, cx: &Context<'_>, left_ms: u64) {
    if left_ms > 0 {
        let into = (left_ms - 1) % SECOND_MS + 1;
        ui.wake_at(cx.env.now + into as f64 / SECOND_MS as f64);
    }
}

/// One line of small print in `rect`.
pub(super) fn caption(ui: &mut Ui<'_>, rect: Rect, words: &str, tone: Tone, id: Id) -> Result<()> {
    let label = Label::new(words).style(style(ui)).tone(tone).id(id);
    ui.label(rect, label)?;
    Ok(())
}

/// The style of the small print that frames the content.
pub(super) fn style(ui: &Ui<'_>) -> TextStyle {
    text::frame(ui, CAPTION)
}

/// A sentence from the top of `area`, over as many lines as fit and at
/// most [`NOTE_LINES`]. Returns how high it came out.
pub(super) fn sentence(
    ui: &mut Ui<'_>,
    area: Rect,
    words: &str,
    tone: Tone,
    id: Id,
) -> Result<f32> {
    let style = style(ui);
    let line = text::line(ui, style);
    let room = (area.height() / line).floor();
    if room < 1.0 {
        return Ok(0.0);
    }
    let most = NOTE_LINES.min(room as u32);
    let lines = text::lines(ui, words, style, area.width(), most)?;
    let height = lines as f32 * line;
    let rect = Rect::new(area.left(), area.top(), area.width(), height);
    let label = Label::new(words)
        .style(style)
        .tone(tone)
        .lines(lines)
        .id(id);
    ui.label(rect, label)?;
    Ok(height)
}

/// The tile of an app in the middle of `area`. Without one yet it is the
/// neutral tile.
pub(super) fn tile(ui: &mut Ui<'_>, area: Rect, tile: Option<&Tile>) -> Result<()> {
    let square = area.centered(Size::new(APP_TILE, APP_TILE));
    let tile = tile.unwrap_or(&Tile::Generic);
    appicons::paint(
        ui.painter(),
        tile,
        square.origin,
        APP_TILE,
        ui.palette().is_light(),
    )
}

/// Buttons side by side from the left of `row`, each as wide as its label
/// asks. When they do not fit they share the row.
pub(super) fn buttons(ui: &mut Ui<'_>, row: Rect, list: &[(Id, Button<'_>)]) -> Result<()> {
    let mut widths = Vec::with_capacity(list.len());
    for (_, button) in list {
        widths.push(ui.button_width(button.label)?);
    }
    let gaps = BUTTON_GAP * list.len().saturating_sub(1) as f32;
    let wanted: f32 = widths.iter().sum();
    let share = ((row.width() - gaps) / wanted.max(1.0)).min(1.0);
    let mut left = row.left();
    for ((id, button), width) in list.iter().zip(widths) {
        let width = (width * share).floor();
        let rect = Rect::new(left, row.top(), width, row.height());
        ui.button(*id, rect, *button)?;
        left += width + BUTTON_GAP;
    }
    Ok(())
}
