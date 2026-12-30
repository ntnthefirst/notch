//! The buttons beside the note: a new one, pin, delete, and at the bottom
//! the deleted ones.

use super::NOTES;
use super::model::NotesModel;
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::pages::context::Context;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::kit::{ICON_BUTTON, SPACE_TIGHT};
use crate::ui::layout::stacked_row;
use crate::ui::{Button, Id, Ui};

pub(super) const NEW: Id = NOTES.child("new");
pub(super) const PIN: Id = NOTES.child("pin");
pub(super) const DELETE: Id = NOTES.child("delete");
pub const DELETED: Id = NOTES.child("deleted");

pub(super) fn draw(
    ui: &mut Ui<'_>,
    rail: Rect,
    notes: &NotesModel<'_>,
    trash: bool,
    cx: &Context<'_>,
) -> Result<()> {
    let word = |text: Text| text.get(cx.lang);
    let (top, bottom) = rail.split_bottom(ICON_BUTTON, SPACE_TIGHT);
    let open = notes.open.and_then(|id| notes.notes.get(id));
    // The deleted notes have their own buttons beside the one picked.
    if let Some(note) = open.filter(|_| !trash) {
        let blank = note.is_blank();
        let place = |index| stacked_row(top, ICON_BUTTON, SPACE_TIGHT, index);
        let new = Button::new(word(Text::NotesNew)).disabled(blank);
        ui.icon_button(NEW, place(0), new, Icon::Add)?;
        let pinned = note.is_pinned();
        let name = if pinned {
            Text::NotesUnpin
        } else {
            Text::NotesPin
        };
        let pin = Button::new(word(name)).toggled(pinned).disabled(blank);
        ui.icon_button(PIN, place(1), pin, Icon::Pin)?;
        let delete = Button::new(word(Text::NotesDelete)).disabled(blank && !pinned);
        ui.icon_button(DELETE, place(2), delete, Icon::Delete)?;
    }
    if !notes.notes.deleted().is_empty() {
        let deleted = Button::new(word(Text::NotesDeleted)).toggled(trash);
        ui.icon_button(DELETED, bottom, deleted, Icon::Undo)?;
    }
    Ok(())
}
