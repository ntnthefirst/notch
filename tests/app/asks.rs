//! What a part can ask of the rest of the app, and what the pages get
//! done without one: the keyboard, a drag, and other settings.

use std::path::PathBuf;

use notch::app::parts::Ask;
use notch::app::parts::settings::shown;
use notch::app::requests::NO_PLACE_FOR_FILES;
use notch::ipc::{Request, Response};
use notch::pages::effect::Copied;
use notch::pages::{Carried, Typing};
use notch::panel::{Content, Drops};
use notch::platform::message::Message;
use notch::platform::window::{self, WindowId};
use notch::reveal::State;
use notch::settings::general::Mode;
use notch::settings::pages::Page;
use notch::settings::store;
use notch::shelf::payload::{Feedback, Offer};
use notch::shelf::targets::Target;
use notch::storage::DataDir;
use notch::ui::Id;

use crate::support::{App, SETTLE_MS, on_a_hidden_desktop};

const FIELD: Id = Id::new("calendar").child("entry");
const REPORT: &str = r"C:\made-up\report.pdf";
const EDITOR: WindowId = WindowId::from_raw(20);

#[test]
fn a_field_borrows_the_keyboard_and_gives_it_back() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("typing");
        app.desk.foreground.set(Some(EDITOR));
        app.until(|app| app.look(|_, cx| cx.models.planner.is_none()));
        app.open(Page::Calendar);
        app.until(|app| app.look(|_, cx| cx.models.planner.is_some()));
        app.pass(SETTLE_MS);
        app.click(FIELD);
        app.pass(100);
        assert_eq!(app.desk.foreground.get(), Some(app.panel_window()));

        let caret = || app.stage().caret().unwrap().left();
        let empty = caret();
        window::send(app.panel_window(), Message::Char(u16::from(b'm')));
        app.pass(100);
        let typed = caret();
        assert!(typed > empty);
        // What a part brings goes into the same field.
        app.stage()
            .ask(Ask::Type(Typing::Pasted("orgen".to_owned())));
        app.pass(100);
        assert!(caret() > typed);

        app.put_away();
        assert_eq!(app.desk.foreground.get(), Some(EDITOR));
        app.assert_asleep();
    });
}

#[test]
fn a_keyboard_that_windows_refuses_is_asked_for_at_the_next_press() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("refused");
        app.desk.foreground.set(Some(EDITOR));
        app.desk.keyboard_allowed.set(false);
        app.open(Page::Calendar);
        app.until(|app| app.look(|_, cx| cx.models.planner.is_some()));
        app.pass(SETTLE_MS);
        app.click(FIELD);
        app.pass(100);
        assert_eq!(app.desk.foreground.get(), Some(EDITOR));
        app.desk.keyboard_allowed.set(true);
        app.click(FIELD);
        app.pass(100);
        assert_eq!(app.desk.foreground.get(), Some(app.panel_window()));
    });
}

#[test]
fn settings_that_a_part_changes_hold_at_once_and_are_kept() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("settings");
        app.open(Page::Home);
        app.stage().ask(Ask::Settings(Box::new(|settings| {
            settings.pages.set_enabled(Page::Media, false);
            settings.general.mode = Mode::AlwaysVisible;
        })));
        assert!(!app.look(|host, _| host.pages().contains(&Page::Media)));
        app.point_at(crate::support::FAR_AWAY);
        app.pass(5_000);
        assert_eq!(app.state(), State::Small);
        let kept = store::load(&DataDir::new(app.profile.data_dir())).value;
        assert!(!kept.settings().pages.visible().contains(&Page::Media));
        assert_eq!(kept.settings().general.mode, Mode::AlwaysVisible);
    });
}

#[test]
fn a_part_drags_files_and_text_out() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("carry-out");
        let files = vec![PathBuf::from(REPORT)];
        app.stage().ask(Ask::Carry(Carried {
            files: files.clone(),
            picture: None,
        }));
        app.stage()
            .ask(Ask::CarryText(Copied::from("tekst".to_owned())));
        assert_eq!(app.fakes().carry.carried(), [files]);
        assert_eq!(app.fakes().carry.said(), ["tekst"]);
    });
}

#[test]
fn without_a_place_for_it_nothing_is_taken() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("no-place");
        // With their pages switched off, files and text have no place.
        app.stage().ask(Ask::Settings(Box::new(|settings| {
            settings.pages.set_enabled(Page::Tray, false);
            settings.pages.set_enabled(Page::Notes, false);
        })));
        app.open(Page::Home);
        let paths = vec![PathBuf::from(REPORT)];
        let at = notch::geometry::Point::new(400.0, 100.0);
        for offer in [Offer::Files(paths), Offer::Text] {
            assert_eq!(app.stage().hover(&offer, at), Feedback::None);
        }
        let answer = app.call(Request::Files {
            action: Target::Keep,
            files: vec![REPORT.to_owned()],
        });
        assert_eq!(answer, Ok(Response::Refused(NO_PLACE_FOR_FILES.to_owned())));
    });
}

#[test]
fn a_part_opens_the_panel_on_a_page_and_closes_it() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("opens");
        app.stage().ask(Ask::Open(Some(Page::Notes)));
        app.pass(SETTLE_MS);
        assert_eq!((app.state(), app.page()), (State::Open, Some(Page::Notes)));
        app.stage().ask(Ask::Close);
        app.pass(SETTLE_MS);
        assert_ne!(app.state(), State::Open);
        // The settings have a window of their own: the panel stays away.
        app.stage().ask(Ask::ShowSettings);
        app.pass(SETTLE_MS);
        assert!(shown().is_some());
        assert_ne!(app.state(), State::Open);
        app.stage().ask(Ask::Open(None));
        app.pass(SETTLE_MS);
        assert_eq!(app.state(), State::Open);
        app.stage().ask(Ask::Notice(true));
        app.stage().ask(Ask::Notice(false));
        app.stage().ask(Ask::Saving(true));
        app.leave();
        app.assert_asleep();
    });
}
