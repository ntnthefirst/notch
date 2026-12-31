//! The notes page: the notes on the left, the open one on the right, ready
//! to type in. It saves nothing itself and has no save button: the app
//! writes what was typed.

mod input;
mod list;
pub mod model;
mod note;
mod rail;
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;
mod trash;

use super::context::Context;
use super::drops::Hover;
use super::effect::{Effect, Reply};
use super::input::Loose;
use super::layout::hairline_between;
use super::page::{Page, PageId, Want, Wants};
use super::shared::Place;
use super::text;
use crate::edit::{Editor, Mode};
use crate::geometry::{Point, Rect};
use crate::notes::model::NoteId;
use crate::render::Result;
use crate::shelf::payload::{Feedback, Offer, Payload};
use crate::shelf::targets::Action as Take;
use crate::strings::Text;
use crate::theme::kit::{FIELD_PAD, ICON_BUTTON, SPACE};
use crate::theme::notes::{LIST_WIDTH, LIST_WIDTH_MAX};
use crate::theme::pages::ZONE_GAP;
use crate::theme::typography::BODY;
use crate::ui::{Action, Id, Status, Ui};
pub use model::{NotesEffect, NotesModel};
#[cfg(feature = "dev")]
pub use rail::DELETED;
#[cfg(feature = "dev")]
pub use trash::PURGE;

/// Every element of the page is named under this.
const NOTES: Id = Id::new("notes");
/// The field the open note is written in. The app needs it to carry out
/// what was typed, with [`Host::edit_text`](super::Host::edit_text).
pub const FIELD: Id = NOTES.child("note");
pub(crate) const SEARCH: Id = NOTES.child("search");

/// The notes page. It keeps what is searched for, where the lists are
/// scrolled to, and whether the deleted notes show.
#[derive(Debug)]
pub struct Notes {
    search: Editor,
    list: list::List,
    /// The deleted notes show instead of the others.
    trash: bool,
    /// The deleted note that was picked.
    picked: Option<NoteId>,
    /// The deleted note the user is asked about before it goes for good.
    purging: Option<NoteId>,
    /// Text from another program is over the page.
    dropping: bool,
    /// The press that is going on ticked a box, so it selects nothing.
    ticking: bool,
}

impl Default for Notes {
    fn default() -> Self {
        Self {
            search: Editor::new(Mode::SingleLine),
            list: list::List::default(),
            trash: false,
            picked: None,
            purging: None,
            dropping: false,
            ticking: false,
        }
    }
}

/// The two zones: the list, and the note with its buttons.
fn zones(area: Rect, list_width: f32) -> [Rect; 3] {
    let (list, rest) = area.split_left(list_width, 2.0 * ZONE_GAP);
    let (note, rail) = rest.split_right(ICON_BUTTON, SPACE);
    [list, note, rail]
}

impl Page for Notes {
    fn id(&self) -> PageId {
        PageId::Notes
    }

    fn draw(&mut self, ui: &mut Ui<'_>, place: &mut Place<'_>, cx: &Context<'_>) -> Result<()> {
        let area = place.area();
        let Some(notes) = cx.models.notes else {
            let status = Status::loading(Text::NotesLoading.get(cx.lang));
            return ui.status(NOTES.child("loading"), area, status);
        };
        // Nothing left to bring back: the other notes show again.
        self.trash &= !notes.notes.deleted().is_empty();
        let hint = Text::NotesSearch.get(cx.lang);
        // Large text makes the list wider, so the hint can still be read.
        let needed = text::width(ui, hint, BODY)? + 2.0 * FIELD_PAD + 1.0;
        let [list, note, rail] = zones(area, needed.clamp(LIST_WIDTH, LIST_WIDTH_MAX));
        hairline_between(ui, list, note);
        if self.trash {
            let picked = self.picked_in(&notes);
            self.list.draw_deleted(ui, list, &notes, picked, cx)?;
            trash::draw(ui, note, &notes, picked, self.purging, cx)?;
        } else {
            self.list.draw(ui, list, &notes, &self.search, cx)?;
            note::draw(ui, note, &notes, cx)?;
        }
        rail::draw(ui, rail, &notes, self.trash, cx)?;
        if self.dropping {
            note::draw_target(ui, note, cx)?;
        }
        Ok(())
    }

    fn act(&mut self, action: Action, cx: &Context<'_>, reply: &mut Reply<'_>) {
        let Some(notes) = cx.models.notes else {
            return;
        };
        match action {
            Action::Activate(id) => self.activate(id, &notes, reply),
            Action::Point {
                id: SEARCH,
                pointed,
            } => {
                reply.point_text(SEARCH, &mut self.search, pointed);
            }
            Action::Point { id: FIELD, pointed } => self.point(&notes, pointed, reply),
            _ => {}
        }
    }

    fn loose(&mut self, input: Loose, cx: &Context<'_>, reply: &mut Reply<'_>) -> bool {
        let Some(notes) = cx.models.notes else {
            return false;
        };
        match input {
            Loose::Key(stroke) => self.key(stroke, &notes, reply),
            Loose::Text(typing) => self.typed(typing, &notes, reply),
            Loose::Wheel(wheel) => self.wheel(wheel, cx, reply),
        }
    }

    fn hovered(&mut self, hover: Hover<'_>, cx: &Context<'_>) -> Feedback {
        self.dropping = cx.models.notes.is_some()
            && matches!(
                hover,
                Hover::Over {
                    offer: Offer::Text,
                    ..
                }
            );
        if self.dropping {
            Feedback::Copy
        } else {
            Feedback::None
        }
    }

    fn dropped(
        &mut self,
        payload: Payload,
        _at: Point,
        cx: &Context<'_>,
        reply: &mut Reply<'_>,
    ) -> Feedback {
        self.dropping = false;
        // A file is not for this page.
        let Payload::Text(text) = payload else {
            return Feedback::None;
        };
        if cx.models.notes.is_none() || text.trim().is_empty() {
            return Feedback::None;
        }
        self.trash = false;
        reply.ask(Effect::Take(Take::Note(text)));
        Feedback::Copy
    }

    fn first_focus(&self) -> Option<Id> {
        Some(FIELD)
    }

    fn hidden(&mut self) {
        self.trash = false;
        self.purging = None;
        self.dropping = false;
        self.ticking = false;
    }

    fn text_of<'a>(&'a self, id: Id, cx: &Context<'a>) -> Option<&'a str> {
        match id {
            SEARCH => Some(self.search.text()),
            FIELD => {
                let notes = cx.models.notes?;
                let open = notes.notes.get(notes.open?)?;
                Some(open.editor().text())
            }
            _ => None,
        }
    }

    fn wants(&self, _cx: &Context<'_>) -> Wants {
        Wants::NONE.with(Want::Notes)
    }
}
