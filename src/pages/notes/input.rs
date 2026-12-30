//! What the user does on the notes page, and what that asks for.

use super::model::{NotesEffect, NotesModel};
use super::{FIELD, Notes, SEARCH, list, rail, trash};
use crate::notes::model::NoteId;
use crate::pages::context::Context;
use crate::pages::effect::{Effect, Reply};
use crate::pages::input::Wheel;
use crate::pages::{TextEdit, Typing};
use crate::theme::media::WHEEL_NOTCH;
use crate::theme::notes::NOTE_TEXT;
use crate::ui::{Id, Key, Phase, Pointed, Stroke};

/// The lines a note moves for one notch of the wheel.
const WHEEL_LINES: f32 = 2.0;

fn ask(reply: &mut Reply<'_>, effect: NotesEffect) {
    reply.ask(Effect::Notes(effect));
}

/// Gives the keyboard to the note, to type on where the user was.
fn focus_note(reply: &mut Reply<'_>) {
    let ring = reply.how().key.is_some();
    reply.kit.interaction_mut().set_focus(Some(FIELD), ring);
}

impl Notes {
    /// The deleted note whose text shows: the one picked, or the one
    /// deleted last.
    pub(super) fn picked_in(&self, notes: &NotesModel<'_>) -> Option<NoteId> {
        let picked = self
            .picked
            .filter(|id| notes.notes.get_deleted(*id).is_some());
        picked.or_else(|| notes.notes.deleted().first().map(|note| note.id()))
    }

    pub(super) fn activate(&mut self, id: Id, notes: &NotesModel<'_>, reply: &mut Reply<'_>) {
        if self.trash {
            self.in_trash(id, notes, reply);
            return;
        }
        let open = notes.open.and_then(|id| notes.notes.get(id));
        match (id, open) {
            (rail::DELETED, _) => {
                self.trash = true;
                self.purging = None;
            }
            (rail::NEW, _) => {
                ask(reply, NotesEffect::New);
                focus_note(reply);
            }
            (rail::PIN, Some(note)) => {
                ask(reply, NotesEffect::Pin(note.id(), !note.is_pinned()));
            }
            (rail::DELETE, Some(note)) => ask(reply, NotesEffect::Delete(note.id())),
            _ => {
                if let Some(id) = list::note_at(notes.notes.iter(), id) {
                    ask(reply, NotesEffect::Open(id));
                    focus_note(reply);
                }
            }
        }
    }

    fn in_trash(&mut self, id: Id, notes: &NotesModel<'_>, reply: &mut Reply<'_>) {
        let picked = self.picked_in(notes);
        match (id, picked) {
            (rail::DELETED, _) => self.trash = false,
            (trash::KEEP, _) => self.purging = None,
            (trash::RESTORE, Some(note)) => {
                ask(reply, NotesEffect::Restore(note));
                self.trash = false;
                focus_note(reply);
            }
            (trash::PURGE, Some(note)) if self.purging == Some(note) => {
                ask(reply, NotesEffect::Purge(note));
                self.purging = None;
            }
            (trash::PURGE, Some(note)) => self.purging = Some(note),
            _ => {
                if let Some(note) = list::note_at(notes.notes.deleted().iter(), id) {
                    self.picked = Some(note);
                    self.purging = None;
                }
            }
        }
    }

    /// A press or a drag on the note: on a box it ticks, anywhere else it
    /// is for the text.
    pub(super) fn point(
        &mut self,
        notes: &NotesModel<'_>,
        pointed: Pointed,
        reply: &mut Reply<'_>,
    ) {
        let Some(open) = notes.open else {
            return;
        };
        if pointed.phase == Phase::Down {
            let at = reply.kit.box_at(FIELD, pointed.at);
            self.ticking = at.is_some();
            if let Some(at) = at {
                ask(reply, NotesEffect::Tick(open, at));
            }
        }
        if !self.ticking {
            let shift = reply.shift();
            let edit = TextEdit::Point { pointed, shift };
            ask(reply, NotesEffect::Edit(open, edit));
        }
    }

    pub(super) fn key(
        &mut self,
        stroke: Stroke,
        notes: &NotesModel<'_>,
        reply: &mut Reply<'_>,
    ) -> bool {
        if self.trash {
            let leave = stroke.key == Key::Escape;
            self.trash &= !leave;
            return leave;
        }
        let focused = reply.kit.interaction().focused();
        if focused == Some(SEARCH) {
            return self.search_key(stroke, notes, reply);
        }
        if focused == Some(FIELD) {
            return note_key(stroke, notes, reply);
        }
        let row = focused.and_then(|id| list::note_at(notes.notes.iter(), id));
        match row {
            Some(row) if stroke.key == Key::Delete => {
                ask(reply, NotesEffect::Delete(row));
                true
            }
            _ => false,
        }
    }

    fn search_key(
        &mut self,
        stroke: Stroke,
        notes: &NotesModel<'_>,
        reply: &mut Reply<'_>,
    ) -> bool {
        match stroke.key {
            Key::Escape if !self.search.is_empty() => {
                self.search.set_text("");
                true
            }
            Key::Enter => {
                let first = list::shown(notes, self.search.text()).first().copied();
                if let Some(note) = first {
                    ask(reply, NotesEffect::Open(note.id()));
                    focus_note(reply);
                }
                true
            }
            _ => reply.type_key(SEARCH, &mut self.search, stroke),
        }
    }

    /// Text that was typed or pasted. It goes to the search field when
    /// that has the keyboard, and else into the note: typing starts at
    /// once.
    pub(super) fn typed(
        &mut self,
        typing: Typing,
        notes: &NotesModel<'_>,
        reply: &mut Reply<'_>,
    ) -> bool {
        if self.trash {
            return false;
        }
        let focused = reply.kit.interaction().focused();
        if focused == Some(SEARCH) {
            typing.enter(&mut self.search);
            return true;
        }
        let Some(open) = notes.open else {
            return false;
        };
        if focused != Some(FIELD) {
            // A space or Enter on a button is for the button.
            if matches!(typing, Typing::Char(typed) if typed.is_whitespace() || typed.is_control())
            {
                return false;
            }
            focus_note(reply);
        }
        ask(reply, NotesEffect::Edit(open, TextEdit::Text(typing)));
        true
    }

    pub(super) fn wheel(&mut self, wheel: Wheel, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        if wheel.dy == 0 || wheel.is_sideways() {
            return false;
        }
        if self
            .list
            .area
            .is_some_and(|area| wheel.at.x <= area.right())
        {
            return wheel.scroll(&mut self.list.scroll, cx);
        }
        let notches = -wheel.dy as f32 / WHEEL_NOTCH as f32;
        let by = notches * WHEEL_LINES * reply.kit.typesetter().scaled(NOTE_TEXT).line;
        !self.trash && reply.kit.scroll_field(FIELD, by)
    }
}

/// A key for the text of the open note.
fn note_key(stroke: Stroke, notes: &NotesModel<'_>, reply: &mut Reply<'_>) -> bool {
    let Some(note) = notes.open.and_then(|id| notes.notes.get(id)) else {
        return false;
    };
    if stroke.key == Key::Escape {
        return false;
    }
    let effect = if stroke.key == Key::Enter && stroke.ctrl {
        NotesEffect::Tick(note.id(), note.editor().caret())
    } else {
        NotesEffect::Edit(note.id(), TextEdit::Key(stroke))
    };
    ask(reply, effect);
    true
}
