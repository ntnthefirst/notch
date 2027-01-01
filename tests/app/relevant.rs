//! Only the pages with something to show stand in the row of the running
//! app, and every way of asking for a page still gets it there.

use notch::app::parts::Ask;
use notch::ipc::{Request, Response};
use notch::json;
use notch::notifications::{Access, Content, Notification};
use notch::pages::Effect;
use notch::platform::dragdrop::{DropEvent, ScreenPoint};
use notch::platform::service_window::{message, timer};
use notch::reveal::State;
use notch::settings::pages::Page;
use notch::shelf::payload::Offer;
use notch::shelf::targets::Target;
use notch::theme::handover::QUIET_MS;
use windows::Win32::UI::Shell::NIN_SELECT;

use crate::pages::song;
use crate::requests::tool;
use crate::support::{App, ON_PANEL, SETTLE_MS, on_a_hidden_desktop};

impl App {
    fn row(&self) -> Vec<Page> {
        self.look(|host, _| host.pages().to_vec())
    }

    /// The panel is out with the pointer on it, on a page nobody chose.
    fn hold_open(&self) {
        self.point_at(ON_PANEL);
        self.pass(SETTLE_MS);
        assert_eq!(self.state(), State::Open);
    }

    /// The panel opened on `page` for whoever asked, and has its tab.
    fn landed_on(&self, page: Page) {
        self.hold_open();
        assert_eq!(self.page(), Some(page));
        assert!(self.row().contains(&page), "{:?}", self.row());
    }
}

#[test]
fn a_new_app_shows_what_can_be_started_and_sleeps() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-quiet");
        app.running.panel().remote().open();
        app.hold_open();
        assert_eq!(
            app.row(),
            [Page::Home, Page::Calendar, Page::Notes, Page::Focus]
        );
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn the_shortcut_for_an_empty_clipboard_still_opens_it() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-shortcut");
        app.running.panel().open_page(Page::Clipboard);
        app.landed_on(Page::Clipboard);
    });
}

#[test]
fn a_part_that_wants_a_page_gets_it() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-goto");
        app.stage().ask(Ask::Do(Effect::GoTo(Page::Widgets)));
        app.landed_on(Page::Widgets);
        app.stage().ask(Ask::Do(Effect::GoTo(Page::Ai)));
        app.pass(SETTLE_MS);
        app.landed_on(Page::Ai);
        assert!(app.row().contains(&Page::Widgets));
    });
}

#[test]
fn files_from_explorer_over_the_pipe_open_the_tray() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-files");
        let answer = app.call(Request::Files {
            action: Target::Convert,
            files: vec![r"C:\made-up\one.png".to_owned()],
        });
        assert_eq!(answer, Ok(Response::Taken { files: 1 }));
        app.clock.advance_ms(QUIET_MS);
        app.deliver(message::TIMER, timer::HANDOVER, 0);
        app.until(|app| app.state() == State::Open);
        app.landed_on(Page::Tray);
    });
}

#[test]
fn a_file_dragged_over_the_open_panel_brings_the_tray() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-drag");
        app.running.panel().remote().open();
        app.hold_open();
        assert!(!app.row().contains(&Page::Tray));
        app.running.panel().dragged(DropEvent::Enter {
            offer: Offer::Files(vec![r"C:\made-up\one.png".into()]),
            at: ScreenPoint { x: 960, y: 60 },
        });
        app.pass(SETTLE_MS);
        assert_eq!(app.page(), Some(Page::Tray));
        assert!(app.row().contains(&Page::Tray));
        app.running.panel().dragged(DropEvent::Leave);
    });
}

#[test]
fn the_tray_icon_asks_for_no_page_so_one_without_a_use_is_passed_over() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-opens-on");
        app.stage().ask(Ask::Settings(Box::new(|settings| {
            settings.pages.opens.0 = Some(Page::Media);
        })));
        app.deliver(message::TRAY, 0, NIN_SELECT as isize);
        app.hold_open();
        assert_eq!(app.page(), Some(Page::Home));
        assert!(!app.row().contains(&Page::Media));
    });
}

#[test]
fn music_that_starts_gets_a_tab_and_the_open_page_stays() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-music");
        app.until(|app| app.fakes().players.is_watched());
        app.running.panel().remote().open();
        app.hold_open();
        app.fakes().players.tell(song());
        app.until(|app| app.row().contains(&Page::Media));
        assert_eq!(app.page(), Some(Page::Home));
        app.put_away();
        app.assert_asleep();
    });
}

impl App {
    /// One notification of another app, that Windows lets the notch read.
    fn a_notification_waits(&self) {
        let inbox = &self.fakes().inbox;
        inbox.allow(Access::Allowed);
        inbox.put(Ok(vec![note()]));
    }

    /// The panel opened and everything that was on its way has arrived.
    fn opened(&self) {
        self.running.panel().remote().open();
        self.hold_open();
        self.pass(SETTLE_MS);
    }
}

fn note() -> Notification {
    Notification {
        id: 1,
        app_id: "sample.post".to_owned(),
        app_name: "Post".to_owned(),
        title: Content::new("Made up"),
        body: Content::new("Made up"),
        arrived_unix_ms: 1,
    }
}

#[test]
fn notifications_show_when_windows_lets_them_be_read_and_there_are_some() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-notifications");
        app.fakes().inbox.allow(Access::Allowed);
        app.opened();
        assert!(!app.row().contains(&Page::Notifications));
        app.leave();
        app.fakes().inbox.put(Ok(vec![note()]));
        app.opened();
        app.until(|app| app.row().contains(&Page::Notifications));
        assert_eq!(app.page(), Some(Page::Home));
        // One look per opening, and the user is asked nothing.
        assert_eq!(app.fakes().inbox.fetches(), 2);
        assert_eq!(app.fakes().inbox.requests(), 0);
    });
}

#[test]
fn notifications_that_may_not_be_read_get_no_tab_and_are_not_asked_for() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-denied");
        app.a_notification_waits();
        app.fakes().inbox.allow(Access::Denied);
        app.opened();
        assert!(!app.row().contains(&Page::Notifications));
        assert_eq!(app.fakes().inbox.fetches(), 0);
        assert_eq!(app.fakes().inbox.requests(), 0);
    });
}

#[test]
fn a_late_answer_adds_the_tab_without_moving_the_open_page() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-late");
        app.a_notification_waits();
        app.fakes().inbox.answer_slowly();
        app.opened();
        assert_eq!(app.page(), Some(Page::Home));
        assert!(!app.row().contains(&Page::Notifications));
        app.fakes().inbox.answer_now();
        app.until(|app| app.row().contains(&Page::Notifications));
        assert_eq!(app.page(), Some(Page::Home));
    });
}

#[test]
fn a_widget_and_a_question_of_a_tool_get_their_pages_a_tab() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("row-tools");
        let widget = r#"{"version": 1, "id": "build", "title": "Build",
            "elements": [{"type": "text", "text": "Green"}]}"#;
        let set = app.call(Request::SetWidget {
            client: tool(),
            id: "build".to_owned(),
            widget: json::parse(widget).unwrap(),
        });
        assert_eq!(set, Ok(Response::Done));
        app.put_a_question();
        app.running.panel().remote().open();
        app.hold_open();
        // Both come from other threads and may be a moment behind.
        app.until(|app| {
            let row = app.row();
            row.contains(&Page::Widgets) && row.contains(&Page::Ai)
        });
    });
}
