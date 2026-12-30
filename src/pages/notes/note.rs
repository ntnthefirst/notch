//! The open note: a field as high as the page, the sentence under it when
//! something went wrong, and what shows while text is dragged over it.

use super::model::{NotesModel, ticks};
use super::{FIELD, NOTES};
use crate::geometry::Rect;
use crate::pages::context::Context;
use crate::pages::text;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::kit::{FIELD_PAD, RADIUS_SMALL, SPACE, SPACE_TIGHT};
use crate::theme::notes::{DROP_LINE, NOTE_TEXT, PROBLEM_LINES};
use crate::theme::typography::{BODY, CAPTION};
use crate::ui::layout::Insets;
use crate::ui::{Field, Id, Label, Tone, Ui};

const PROBLEM: Id = NOTES.child("problem");
const DROP: Id = NOTES.child("drop");

/// Draws the sentence about what went wrong at the bottom of `zone`, and
/// returns the room above it.
pub(super) fn problem(ui: &mut Ui<'_>, zone: Rect, sentence: Option<&str>) -> Result<Rect> {
    let Some(sentence) = sentence else {
        return Ok(zone);
    };
    let style = text::frame(ui, CAPTION);
    let width = zone.width() - 2.0 * FIELD_PAD;
    let lines = text::lines(ui, sentence, style, width, PROBLEM_LINES)?;
    let height = lines as f32 * text::line(ui, style);
    let (rest, line) = zone.split_bottom(height, SPACE_TIGHT);
    let line = line.inset(Insets::symmetric(FIELD_PAD, 0.0));
    let label = Label::new(sentence)
        .style(style)
        .tone(Tone::Negative)
        .lines(lines)
        .id(PROBLEM);
    ui.label(line, label)?;
    Ok(rest)
}

pub(super) fn draw(
    ui: &mut Ui<'_>,
    zone: Rect,
    notes: &NotesModel<'_>,
    cx: &Context<'_>,
) -> Result<()> {
    let room = problem(ui, zone, notes.problem)?;
    let Some(note) = notes.open.and_then(|id| notes.notes.get(id)) else {
        return Ok(());
    };
    // A first note says what to do; later ones need one word less.
    let others = notes
        .notes
        .iter()
        .any(|other| other.id() != note.id() && !other.is_blank());
    let hint = if others {
        Text::NotesType
    } else {
        Text::NotesEmpty
    };
    let field = Field::new(Text::NotesField.get(cx.lang), note.editor())
        .placeholder(hint.get(cx.lang))
        .style(NOTE_TEXT)
        .plain()
        .ticks(ticks);
    ui.text_field(FIELD, room, &field)
}

/// Over the note while text is dragged over the page.
pub(super) fn draw_target(ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
    let zone = ui.snap_rect(zone);
    let palette = ui.palette();
    let painter = ui.painter();
    painter.fill_rounded(zone, RADIUS_SMALL, palette.shell);
    painter.fill_rounded(zone, RADIUS_SMALL, palette.tint);
    let inside = zone.grown(-DROP_LINE / 2.0);
    painter.stroke_rounded(inside, RADIUS_SMALL, DROP_LINE, palette.accent);
    let words = Text::NotesDrop.get(cx.lang);
    let height = 2.0 * text::line(ui, BODY);
    let room = zone.inset(Insets::symmetric(SPACE, 0.0));
    let middle = Rect::new(
        room.left(),
        zone.center().y - text::line(ui, BODY) / 2.0,
        room.width(),
        height.min(zone.height() / 2.0),
    );
    let label = Label::new(words).tone(Tone::Accent).centered().lines(2);
    ui.label(middle, label.id(DROP))?;
    Ok(())
}
