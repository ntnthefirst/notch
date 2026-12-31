//! The tray on the panel of the running app, with files made for the test
//! and stand-ins for other programs and the phone.

use std::path::PathBuf;

use notch::app::parts::Ask;
use notch::geometry::Point;
use notch::ipc::{Request, Response};
use notch::notifications::OpenError;
use notch::opener::fake::Opened;
use notch::pages::tray::model::View;
use notch::pages::{Carried, Effect, TrayEffect};
use notch::panel::Drops;
use notch::platform::service_window::{message, timer};
use notch::settings::pages::Page;
use notch::shelf::carry::DragEnd;
use notch::shelf::model::ItemId;
use notch::shelf::payload::{Feedback, Offer, Payload};
use notch::shelf::targets::{Action, Target};
use notch::theme::handover::QUIET_MS;
use notch::ui::Id;

use crate::support::{App, SETTLE_MS, on_a_hidden_desktop};

const TRAY: Id = Id::new("tray");
const TO_CONVERT: Id = TRAY.child("to-convert");
const TO_PHONE: Id = TRAY.child("to-phone");
const REMOVE: Id = TRAY.child("remove");
const ZIP: Id = TRAY.child("conversion").child("choices").child("zip");

impl App {
    /// A file of this test, in its own folder.
    pub fn file(&self, name: &str) -> PathBuf {
        let folder = self.profile.data_dir().join("files");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(name);
        std::fs::write(&file, "made for a test").unwrap();
        file
    }

    fn take(&self, action: Action) {
        self.stage().ask(Ask::Do(Effect::Take(action)));
    }

    pub fn kept(&self) -> Vec<(ItemId, PathBuf)> {
        self.look(|_, cx| {
            let Some(tray) = cx.models.tray else {
                return Vec::new();
            };
            let items = tray.shelf.items().iter();
            items.map(|item| (item.id, item.path.clone())).collect()
        })
    }

    /// The files that wait for a format.
    pub fn to_convert(&self) -> Vec<PathBuf> {
        self.look(|_, cx| {
            let tray = cx.models.tray;
            tray.map_or_else(Vec::new, |tray| tray.conversion.inputs.to_vec())
        })
    }

    pub fn view(&self) -> View {
        self.look(|_, cx| cx.models.tray.unwrap().view)
    }

    pub fn tray_problem(&self) -> Option<String> {
        self.look(|_, cx| cx.models.tray?.problem.map(str::to_owned))
    }

    /// Opens the tray with these files on it.
    fn with_files(&self, names: &[&str]) -> Vec<PathBuf> {
        let files: Vec<PathBuf> = names.iter().map(|name| self.file(name)).collect();
        self.take(Action::Keep(files.clone()));
        self.open(Page::Tray);
        self.until(|app| app.kept().len() == files.len());
        self.pass(SETTLE_MS);
        files
    }
}

#[test]
fn kept_files_show_and_can_be_taken_off() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("tray-keep");
        let files = app.with_files(&["een.txt"]);
        app.click(REMOVE);
        app.pass(SETTLE_MS);
        assert!(app.kept().is_empty());
        assert!(files[0].exists());
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn files_from_explorer_reach_the_tray() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("tray-explorer");
        let file = app.file("verslag.txt");
        let answer = app.call(Request::Files {
            action: Target::Keep,
            files: vec![file.display().to_string()],
        });
        assert_eq!(answer, Ok(Response::Taken { files: 1 }));
        app.clock.advance_ms(QUIET_MS);
        app.deliver(message::TIMER, timer::HANDOVER, 0);
        app.until(|app| !app.kept().is_empty());
        assert_eq!(app.kept()[0].1, file);
        app.assert_asleep();
    });
}

#[test]
fn a_conversion_runs_the_helper_and_its_end_shows() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("tray-convert");
        app.with_files(&["een.txt"]);
        app.click(TO_CONVERT);
        app.pass(SETTLE_MS);
        assert_eq!(app.view(), View::Convert);
        app.until(|app| {
            app.pass(10);
            app.shows(ZIP)
        });
        app.pass(SETTLE_MS);
        app.click(ZIP);
        app.until(|app| !app.fakes().children.asked().is_empty());
        app.leave();
        // Which format was picked is kept with the other habits.
        let habits = app.profile.data_dir().join("habits.txt");
        let habits = std::fs::read_to_string(habits).unwrap();
        assert!(habits.contains("\tzip\t"), "{habits}");
        // The stand-in writes nothing, so it ends without a result.
        app.until(|app| app.look(|_, cx| cx.models.tray.unwrap().finished.is_some()));
        app.assert_asleep();
    });
}

#[test]
fn the_phone_is_shared_with_only_while_the_code_shows() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("tray-phone");
        app.with_files(&["foto.txt"]);
        app.click(TO_PHONE);
        app.until(|app| {
            app.pass(10);
            !app.fakes().sharing.started().is_empty()
        });
        assert_eq!(app.view(), View::Phone);
        app.put_away();
        assert_eq!(app.view(), View::Shelf);
        app.assert_asleep();
        assert_eq!(app.fakes().sharing.started().len(), 1);
    });
}

#[test]
fn files_are_opened_and_dragged_out() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("tray-out");
        let files = app.with_files(&["een.txt"]);
        let open = TrayEffect::Open(files[0].clone());
        app.stage().ask(Ask::Do(Effect::Tray(open)));
        app.until(|app| !app.fakes().opener.opened().is_empty());
        assert_eq!(
            app.fakes().opener.opened(),
            [Opened::File(files[0].clone())]
        );

        app.fakes().carry.end_with(DragEnd::Failed);
        app.stage().ask(Ask::Carry(Carried {
            files: files.clone(),
            picture: None,
        }));
        assert_eq!(app.fakes().carry.carried(), std::slice::from_ref(&files));
        assert!(app.tray_problem().is_some());
    });
}

#[test]
fn a_file_that_cannot_be_opened_says_so() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("tray-refused");
        let files = app.with_files(&["een.txt"]);
        app.fakes().opener.fail_with(Some(OpenError::NotFound));
        let open = TrayEffect::Open(files[0].clone());
        app.stage().ask(Ask::Do(Effect::Tray(open)));
        app.until(|app| app.tray_problem().is_some());
    });
}

#[test]
fn files_dragged_in_from_another_program_are_kept() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("tray-drop");
        let file = app.file("brief.txt");
        app.open(Page::Tray);
        app.until(|app| app.look(|_, cx| cx.models.tray.is_some()));
        app.pass(SETTLE_MS);
        // The target to keep files is the first of the three.
        let at = Point::new(120.0, 100.0);
        let offer = Offer::Files(vec![file.clone()]);
        assert_ne!(app.stage().hover(&offer, at), Feedback::None);
        app.pass(SETTLE_MS);
        let payload = Payload::Files(vec![file.clone()]);
        assert_ne!(app.stage().dropped(payload, at), Feedback::None);
        app.until(|app| !app.kept().is_empty());
        assert_eq!(app.kept()[0].1, file);
    });
}
