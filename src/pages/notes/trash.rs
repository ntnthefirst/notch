//! Beside the list of deleted notes: what the picked one says, and the two
//! things to do with it.

use super::NOTES;
use super::model::NotesModel;
use crate::geometry::Rect;
use crate::notes::model::NoteId;
use crate::pages::context::Context;
use crate::pages::{notes::note, text};
use crate::render::Result;
use crate::strings::{Lang, Text};
use crate::theme::kit::{CONTROL, FIELD_PAD, FIELD_PAD_VERTICAL, SPACE};
use crate::theme::notes::NOTE_TEXT;
use crate::theme::typography::CAPTION;
use crate::ui::layout::Insets;
use crate::ui::{Button, Id, Label, Status, Tone, Ui};

pub(super) const RESTORE: Id = NOTES.child("restore");
pub const PURGE: Id = NOTES.child("purge");
pub(super) const KEEP: Id = NOTES.child("keep");
const PREVIEW: Id = NOTES.child("preview");
const WARNING: Id = NOTES.child("warning");
const NOTHING: Id = NOTES.child("trash-empty");

pub(super) fn draw(
    ui: &mut Ui<'_>,
    zone: Rect,
    notes: &NotesModel<'_>,
    picked: Option<NoteId>,
    purging: Option<NoteId>,
    cx: &Context<'_>,
) -> Result<()> {
    let zone = note::problem(ui, zone, notes.problem)?;
    let Some(note) = picked.and_then(|id| notes.notes.get_deleted(id)) else {
        let status = Status::empty(Text::NotesTrashEmpty.get(cx.lang), "");
        return ui.status(NOTHING, zone, status);
    };
    let (mut above, buttons) = zone.split_bottom(CONTROL, SPACE);
    let asked = purging == picked;
    if asked {
        let style = text::frame(ui, CAPTION);
        let (rest, line) = above.split_bottom(text::line(ui, style), SPACE);
        let words = Text::NotesPurgeWarning.get(cx.lang);
        let label = Label::new(words).style(style).tone(Tone::Negative);
        ui.label(
            line.inset(Insets::symmetric(FIELD_PAD, 0.0)),
            label.id(WARNING),
        )?;
        above = rest;
    }
    let room = above.inset(Insets::symmetric(FIELD_PAD, FIELD_PAD_VERTICAL));
    let line = text::line(ui, NOTE_TEXT);
    // With very large text under a question there is no line left: the
    // list still says which note this is about.
    let lines = (room.height() / line).floor();
    if lines >= 1.0 {
        // A label of one line keeps no line breaks: the title is that
        // one line.
        let words = if lines < 2.0 {
            note.title_in(cx.lang)
        } else {
            note.text()
        };
        let preview = Label::new(words)
            .style(NOTE_TEXT)
            .tone(Tone::Secondary)
            .lines(lines as u32)
            .id(PREVIEW);
        let (shown, _) = room.split_top(lines * line, 0.0);
        ui.label(shown, preview)?;
    }
    actions(ui, buttons, asked, cx.lang)
}

/// Bring it back, or delete it for good, which is asked twice.
fn actions(ui: &mut Ui<'_>, row: Rect, asked: bool, lang: Lang) -> Result<()> {
    let buttons = if asked {
        [
            (PURGE, Button::new(Text::NotesPurge.get(lang)).danger()),
            (KEEP, Button::new(Text::NotesKeep.get(lang))),
        ]
    } else {
        [
            (RESTORE, Button::new(Text::NotesRestore.get(lang)).primary()),
            (PURGE, Button::new(Text::NotesPurge.get(lang)).danger()),
        ]
    };
    let mut rest = row;
    for (id, button) in buttons {
        let width = ui.button_width(button.label)?.min(rest.width());
        let (place, after) = rest.split_left(width, SPACE);
        ui.button(id, place, button)?;
        rest = after;
    }
    Ok(())
}
