//! The left zone: the search field over the notes, or over the deleted
//! ones their heading.

use super::model::NotesModel;
use super::{NOTES, SEARCH};
use crate::edit::Editor;
use crate::geometry::Rect;
use crate::icons::Icon;
use crate::notes::model::{Note, NoteId};
use crate::notes::search::search;
use crate::pages::context::Context;
use crate::pages::text;
use crate::render::Result;
use crate::strings::Text;
use crate::theme::kit::{CONTROL, FIELD_PAD_VERTICAL, HEADER, SPACE_TIGHT};
use crate::theme::notes::{NOTE_ROW, NOTE_ROW_PAD};
use crate::theme::typography::BODY;
use crate::ui::{Field, Id, Label, Role, Row, Scroll, Tone, Ui};

const AREA: Id = NOTES.child("list");
const ROWS: Id = NOTES.child("rows");
const NONE: Id = NOTES.child("none");

/// The row of the note `id`.
pub(super) const fn row_id(id: NoteId) -> Id {
    ROWS.item(id.number())
}

/// The note behind the row `id`, among `notes`.
pub(super) fn note_at<'a>(mut notes: impl Iterator<Item = &'a Note>, id: Id) -> Option<NoteId> {
    notes.find(|note| row_id(note.id()) == id).map(Note::id)
}

/// The notes that show under what is searched for, in their order.
pub(super) fn shown<'a>(notes: &NotesModel<'a>, query: &str) -> Vec<&'a Note> {
    let ordered = notes.notes.ordered();
    let hits = search(ordered, query);
    hits.into_iter().map(|hit| hit.note).collect()
}

/// Where the list is scrolled to, and the row it last brought into view,
/// with its place: a note that moves up is followed.
#[derive(Debug, Default)]
pub(super) struct List {
    pub(super) scroll: Scroll,
    /// Where the list was drawn, for the wheel to know it is over it.
    pub(super) area: Option<Rect>,
    in_view: Option<(Id, usize)>,
}

impl List {
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui<'_>,
        zone: Rect,
        notes: &NotesModel<'_>,
        query: &Editor,
        cx: &Context<'_>,
    ) -> Result<()> {
        // Large text makes the field grow with its line.
        let line_height = text::line(ui, BODY) + 2.0 * FIELD_PAD_VERTICAL;
        let (field, rest) = zone.split_top(CONTROL.max(line_height), SPACE_TIGHT);
        let hint = Text::NotesSearch.get(cx.lang);
        ui.text_field(SEARCH, field, &Field::new(hint, query).placeholder(hint))?;
        let rows = shown(notes, query.text());
        if rows.is_empty() {
            let words = Text::NotesNoMatch.get(cx.lang);
            let label = Label::new(words).tone(Tone::Secondary).centered();
            let (line, _) = rest.split_top(text::line(ui, BODY), 0.0);
            ui.label(line.moved(0.0, SPACE_TIGHT), label.id(NONE))?;
            return Ok(());
        }
        self.rows(ui, rest, &rows, notes.open, cx)
    }

    /// The deleted notes, the one deleted last on top.
    pub(super) fn draw_deleted(
        &mut self,
        ui: &mut Ui<'_>,
        zone: Rect,
        notes: &NotesModel<'_>,
        picked: Option<NoteId>,
        cx: &Context<'_>,
    ) -> Result<()> {
        let (header, rest) = zone.split_top(HEADER.max(text::line(ui, BODY)), SPACE_TIGHT);
        ui.section_header(header, Text::NotesDeleted.get(cx.lang))?;
        let rows: Vec<&Note> = notes.notes.deleted().iter().collect();
        self.rows(ui, rest, &rows, picked, cx)
    }

    fn rows(
        &mut self,
        ui: &mut Ui<'_>,
        room: Rect,
        rows: &[&Note],
        chosen: Option<NoteId>,
        cx: &Context<'_>,
    ) -> Result<()> {
        let height = NOTE_ROW.max(text::line(ui, BODY) + NOTE_ROW_PAD);
        self.area = Some(room);
        let (now, pace) = (cx.env.now, cx.env.pace);
        let length = height * rows.len() as f32;
        self.scroll.set_extent(length, room.height(), now, pace);
        self.reveal(ui, rows, chosen, height, cx);
        let name = Text::PageNotes.get(cx.lang);
        let offset = self.scroll.offset(now);
        // The rows in view and one more on each side, so there is always
        // one for the arrow keys to go to.
        let first = ((offset / height) as usize).saturating_sub(1);
        let count = (room.height() / height) as usize + 3;
        ui.scroll_area(AREA, room, name, &mut self.scroll, length, |ui, content| {
            ui.group(ROWS, Role::List, content, name, |ui| {
                for (index, note) in rows.iter().enumerate().skip(first).take(count) {
                    let top = content.top() + height * index as f32;
                    let rect = Rect::new(content.left(), top, content.width(), height);
                    // A note that holds nothing yet is the one being started.
                    let title = if note.is_blank() {
                        Text::NotesNew.get(cx.lang)
                    } else {
                        note.title_in(cx.lang)
                    };
                    let mut row = Row::new(title)
                        .selected(chosen == Some(note.id()))
                        .position(index, rows.len());
                    if note.is_pinned() {
                        row = row.accessory(Icon::Pin);
                    }
                    ui.row(row_id(note.id()), rect, row)?;
                }
                Ok(())
            })
        })
    }

    /// Scrolls to the row the keyboard is on, or else to the open note
    /// when another one was opened.
    fn reveal(
        &mut self,
        ui: &Ui<'_>,
        rows: &[&Note],
        chosen: Option<NoteId>,
        height: f32,
        cx: &Context<'_>,
    ) {
        let walked = rows
            .iter()
            .map(|note| row_id(note.id()))
            .find(|id| ui.pointing(*id).ring);
        let target = walked.or_else(|| chosen.map(row_id));
        let index = rows
            .iter()
            .position(|note| Some(row_id(note.id())) == target);
        let at = target.zip(index);
        if at == self.in_view {
            return;
        }
        if let Some(index) = index {
            let top = height * index as f32;
            self.scroll
                .reveal(top, top + height, cx.env.now, cx.env.pace);
        }
        self.in_view = at;
    }
}
