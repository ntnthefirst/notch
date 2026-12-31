//! The notes on the panel of the running app, down to the files in the
//! folder of the test profile.

use notch::app::parts::Ask;
use notch::geometry::Point;
use notch::notes::store::NoteStore;
use notch::pages::Effect;
use notch::panel::Drops;
use notch::platform::message::Message;
use notch::platform::service_window::{message, timer};
use notch::platform::window;
use notch::settings::pages::Page;
use notch::shelf::payload::{Feedback, Offer, Payload};
use notch::shelf::targets::Action;
use notch::storage::DataDir;
use notch::theme::notes::AUTOSAVE_QUIET_MS;
use notch::ui::Id;

use crate::support::{App, SETTLE_MS, on_a_hidden_desktop};

const NEW: Id = Id::new("notes").child("new");
const DELETE: Id = Id::new("notes").child("delete");

impl App {
    /// The notes on screen, newest first, without the empty ones.
    fn written(&self) -> Vec<String> {
        self.look(|_, cx| {
            let notes = cx.models.notes.unwrap().notes.ordered().into_iter();
            let texts = notes.map(|note| note.text().to_owned());
            texts.filter(|text| !text.is_empty()).collect()
        })
    }

    /// What is in the files.
    fn stored(&self) -> Vec<String> {
        let store = NoteStore::new(DataDir::new(self.profile.data_dir()));
        let notes = store.load().notes;
        let notes = notes.ordered().into_iter();
        notes.map(|note| note.text().to_owned()).collect()
    }

    fn open_notes(&self) {
        self.open(Page::Notes);
        self.until(|app| app.look(|_, cx| cx.models.notes.is_some()));
        self.pass(SETTLE_MS);
    }

    fn type_in(&self, text: &str) {
        for unit in text.encode_utf16() {
            window::send(self.panel_window(), Message::Char(unit));
        }
        self.pass(100);
    }
}

#[test]
fn what_is_typed_is_written_when_the_panel_leaves() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("note-typed");
        app.open_notes();
        app.type_in("melk");
        assert_eq!(app.written(), ["melk"]);
        app.put_away();
        app.until(|app| app.stored() == ["melk"]);
        app.until(|app| app.stage().timer().is_none());
        app.assert_asleep();
    });
}

#[test]
fn what_is_typed_is_written_after_a_quiet_moment() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("note-quiet");
        app.open_notes();
        app.type_in("brood");
        assert!(app.stage().timer().is_some());
        app.clock.advance_ms(AUTOSAVE_QUIET_MS);
        app.deliver(message::TIMER, timer::PARTS, 0);
        app.until(|app| app.stored() == ["brood"]);
    });
}

#[test]
fn when_windows_ends_the_notes_are_written_first() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("note-session");
        app.open_notes();
        app.type_in("kaas");
        app.deliver(message::END_SESSION, 1, 0);
        assert_eq!(app.stored(), ["kaas"]);
    });
}

#[test]
fn dropped_text_becomes_a_note_that_can_be_deleted() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("note-dropped");
        let text = Action::Note("uit de browser".to_owned());
        app.stage().ask(Ask::Do(Effect::Take(text)));
        app.until(|app| app.look(|_, cx| cx.models.notes.is_some()));
        app.pass(SETTLE_MS);
        assert_eq!(app.page(), Some(Page::Notes));
        app.until(|app| app.written() == ["uit de browser"]);
        app.open_notes();
        app.click(NEW);
        app.pass(SETTLE_MS);
        app.type_in("tweede");
        app.click(DELETE);
        app.pass(SETTLE_MS);
        app.until(|app| app.written() == ["uit de browser"]);
        app.until(|app| app.look(|_, cx| cx.models.notes.unwrap().notes.deleted().len() == 1));
        app.leave();
        app.until(|app| app.stage().timer().is_none());
        app.assert_asleep();
    });
}

#[test]
fn notes_that_cannot_be_written_say_so() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("note-blocked");
        app.open_notes();
        // A file where the folder of the notes has to come.
        let data = app.profile.data_dir();
        std::fs::create_dir_all(data).unwrap();
        let _ = std::fs::remove_dir_all(data.join("notes"));
        std::fs::write(data.join("notes"), "").unwrap();
        app.type_in("eieren");
        app.clock.advance_ms(AUTOSAVE_QUIET_MS);
        app.deliver(message::TIMER, timer::PARTS, 0);
        app.until(|app| app.look(|_, cx| cx.models.notes.unwrap().problem.is_some()));
        assert_eq!(app.written(), ["eieren"]);
    });
}

#[test]
fn text_dragged_in_from_another_program_becomes_a_note() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("note-drag");
        app.open_notes();
        let at = Point::new(200.0, 100.0);
        assert_ne!(app.stage().hover(&Offer::Text, at), Feedback::None);
        app.pass(SETTLE_MS);
        let payload = Payload::Text("gesleept".to_owned());
        assert_ne!(app.stage().dropped(payload, at), Feedback::None);
        app.until(|app| app.written() == ["gesleept"]);
    });
}
