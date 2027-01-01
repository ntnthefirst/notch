//! The note on top on the home page: the pinned one, or else the last
//! that was written in. It shows its title and what is still to do in it,
//! to be ticked in place; a note without a checklist shows how it begins.

use super::super::context::Context;
use super::super::effect::{Effect, Reply};
use super::super::notes::NotesEffect;
use super::super::page::PageId;
use super::super::text;
use super::card::{self, rows_in, widget_id};
use crate::geometry::{Rect, Size};
use crate::icons::{Icon, Style};
use crate::notes::model::{CheckLine, Note, NoteId};
use crate::render::Result;
use crate::settings::home::Widget;
use crate::strings::Text;
use crate::theme::home::{NOTE_TITLE_GAP, TASK_BOX, TASK_GAP, TASK_RADIUS, TASK_ROW};
use crate::theme::typography::{BODY, TITLE};
use crate::ui::{Id, Label, Status, Tone, Ui, Value};

const NOTES: Id = widget_id(Widget::Notes);
pub(super) const NEW: Id = NOTES.child("new");
const TEXT: Id = NOTES.child("text");

/// The row of the checklist line at this place among all of its note.
pub(super) const fn task_id(at: usize) -> Id {
    NOTES.child("task").item(at as u64)
}

fn on_top<'a>(cx: &Context<'a>) -> Option<&'a Note> {
    let notes = cx.models.notes?.notes;
    notes.ordered().into_iter().find(|note| !note.is_blank())
}

/// Whether the note on top has something that is still to be done.
pub(super) fn has_open_items(cx: &Context<'_>) -> bool {
    on_top(cx).is_some_and(|note| note.check_lines().iter().any(|line| !line.done))
}

/// Which lines of the checklist show. Those that were open when the note
/// came stay until the page goes, so what is ticked does not slip away
/// under the pointer, and can be unticked.
#[derive(Debug, Default)]
pub(super) struct Tasks {
    /// The note, and how many lines its checklist had.
    of: Option<(NoteId, usize)>,
    shown: Vec<usize>,
}

impl Tasks {
    fn of(&mut self, note: &Note, lines: &[CheckLine]) -> &[usize] {
        let now = Some((note.id(), lines.len()));
        if self.of != now {
            self.of = now;
            let open = |at: &usize| !lines[*at].done;
            self.shown = (0..lines.len()).filter(open).collect();
        }
        &self.shown
    }

    pub(super) fn draw(&mut self, ui: &mut Ui<'_>, zone: Rect, cx: &Context<'_>) -> Result<()> {
        let Some(note) = on_top(cx) else {
            let status = Status::empty(Text::HomeNoNotes.get(cx.lang), "")
                .icon(Icon::Note, Tone::Tertiary)
                .action(NEW, Text::NotesNew.get(cx.lang));
            return ui.status(NOTES.child("empty"), zone, status);
        };
        let lines = note.check_lines();
        let range = note.title_range();
        // A note that begins with its checklist has no title of its own.
        let begins = |line: &CheckLine| line.item.contains(&range.start);
        let title = if lines.iter().any(begins) {
            Text::PageNotes.get(cx.lang)
        } else {
            note.title_in(cx.lang)
        };
        let style = text::name(ui, TITLE);
        let (head, rest) = zone.split_top(text::line(ui, style), NOTE_TITLE_GAP);
        ui.label(
            head,
            Label::new(title).style(style).id(NOTES.child("title")),
        )?;
        let shown = self.of(note, &lines);
        if shown.is_empty() {
            return beginning(ui, rest, note);
        }
        let height = TASK_ROW.max(text::line(ui, text::name(ui, BODY)));
        for (row, at) in shown
            .iter()
            .take(rows_in(rest.height(), height, 0.0))
            .enumerate()
        {
            let top = rest.top() + row as f32 * height;
            let rect = Rect::new(rest.left(), top, rest.width(), height);
            let line = &lines[*at];
            let words = note.text()[line.item.clone()].trim();
            task(ui, rect, *at, words, line.done)?;
        }
        Ok(())
    }
}

/// The text under the title, as far as it fits.
fn beginning(ui: &mut Ui<'_>, rest: Rect, note: &Note) -> Result<()> {
    let body = note.text()[note.title_range().end..].trim();
    let style = text::name(ui, BODY);
    let line = text::line(ui, style);
    let most = (rest.height() / line).floor().max(0.0) as u32;
    if body.is_empty() || most == 0 {
        return Ok(());
    }
    let lines = text::lines(ui, body, style, rest.width(), most)?;
    let rect = Rect::new(rest.left(), rest.top(), rest.width(), lines as f32 * line);
    let label = Label::new(body).style(style).tone(Tone::Secondary);
    ui.label(rect, label.lines(lines).id(TEXT))?;
    Ok(())
}

/// One item with its box. The whole row ticks it.
fn task(ui: &mut Ui<'_>, rect: Rect, at: usize, words: &str, done: bool) -> Result<()> {
    let id = task_id(at);
    card::row(ui, id, rect, words, Value::Toggle(done));
    let (slot, rest) = rect.split_left(TASK_BOX, TASK_GAP);
    let square = ui.snap_rect(slot.centered(Size::new(TASK_BOX, TASK_BOX)));
    let filled = ui.levels(id, done).on.clamp(0.0, 1.0);
    let palette = ui.palette();
    let painter = ui.painter();
    let line = ui.hairline();
    let inside = square.grown(-line / 2.0);
    painter.stroke_rounded(inside, TASK_RADIUS, line, palette.text_tertiary);
    if filled > 0.0 {
        painter.translucent(square, filled, || {
            painter.fill_rounded(square, TASK_RADIUS, palette.accent_fill);
            crate::icons::paint(
                painter.canvas(),
                Icon::Check,
                square.grown(-line),
                palette.on_accent,
                Style::Outline,
            )
        })?;
    }
    let tone = if done { Tone::Tertiary } else { Tone::Primary };
    let label = Label::new(words).style(text::name(ui, BODY)).tone(tone);
    ui.label(rest, label.id(id.child("words")))?;
    Ok(())
}

/// Opens a new note to type in.
pub(super) fn new_note(reply: &mut Reply<'_>) {
    reply.ask(Effect::Notes(NotesEffect::New));
    reply.ask(Effect::GoTo(PageId::Notes));
}

/// Opens the note this widget shows.
pub(super) fn open(cx: &Context<'_>, reply: &mut Reply<'_>) {
    if let Some(note) = on_top(cx) {
        reply.ask(Effect::Notes(NotesEffect::Open(note.id())));
    }
}

/// A control of this widget was used. Returns whether `id` is one of them.
pub(super) fn act(id: Id, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
    if id == NEW {
        new_note(reply);
        return true;
    }
    let Some(note) = on_top(cx) else {
        return false;
    };
    let lines = note.check_lines();
    let Some(at) = (0..lines.len()).find(|at| task_id(*at) == id) else {
        return false;
    };
    let tick = NotesEffect::Tick(note.id(), lines[at].mark.start);
    reply.ask(Effect::Notes(tick));
    true
}
