//! What shows on the small notch though nobody asked: a question that
//! waits, a finished download and the nudge of a focus session. The
//! downloads are real files in a folder of the test.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use notch::app::parts::Ask;
use notch::dev::usage::Usage;
use notch::opener::fake::Opened;
use notch::pages::focus::FocusEffect;
use notch::pages::tray::model::View;
use notch::pages::{Effect, Notice};
use notch::platform::service_window::message;
use notch::platform::window;
use notch::reveal::State;
use notch::settings::pages::Page;
use notch::smart::downloads::Downloads;
use notch::smart::front::{FrontWindow, WindowId};
use notch::theme::focus::{DISTRACTING_APPS, NUDGE_AFTER_MS};
use notch::theme::smart::QUESTION_NOTICE_MS;
use notch::ui::Id;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus};

use crate::support::{App, ON_PANEL, SETTLE_MS, alone_on_a_hidden_desktop, on_a_hidden_desktop};

const NOTCH: Id = Id::new("small-notch");
pub const DISMISS: Id = NOTCH.child("dismiss");
const BACK: Id = NOTCH.child("back");
/// Buttons of a download, in the order they stand in.
const OPEN: Id = NOTCH.child("notice").item(0);
const KEEP: Id = NOTCH.child("notice").item(1);
const CONVERT: Id = NOTCH.child("notice").item(2);
const MINUTE_MS: u64 = 60_000;
const DISMISSALS: &str = "dismissals.txt";

#[derive(Debug, PartialEq)]
enum Seen {
    Question,
    Download,
    Nudge,
    Offers,
}

impl App {
    fn notice(&self) -> Option<Seen> {
        self.look(|_, cx| {
            cx.models.notice.map(|notice| match notice {
                Notice::Question { .. } => Seen::Question,
                Notice::Download { .. } => Seen::Download,
                Notice::Nudge => Seen::Nudge,
                Notice::Offers(_) => Seen::Offers,
            })
        })
    }

    /// The folder with the downloads of this test.
    fn downloads(&self) -> PathBuf {
        self.fakes().downloads.folder().unwrap()
    }

    /// A browser finishes a download of this name.
    fn download(&self, name: &str) -> PathBuf {
        let done = self.downloads().join(name);
        let part = self.downloads().join(format!("{name}.crdownload"));
        std::fs::write(&part, "made for a test").unwrap();
        std::fs::rename(part, &done).unwrap();
        done
    }

    /// Clicks an element of the small notch and keeps the pointer there.
    pub fn press_on(&self, id: Id) {
        self.click(id);
        self.point_at(ON_PANEL);
        self.pass(SETTLE_MS);
    }

    /// Lets the workers do their work for a while.
    fn rest(&self, time: Duration) {
        let start = Instant::now();
        self.until(|_| start.elapsed() > time);
    }

    /// Lets what shows have its time.
    fn let_it_leave(&self) {
        let due = self.stage().timer().unwrap();
        self.ring_at_most(due);
        self.pass(5_000);
    }

    /// The panel is there and took nothing from whoever is at work.
    fn assert_small_without_focus(&self) {
        self.pass(SETTLE_MS);
        assert_eq!(self.state(), State::Small);
        assert!(window::is_visible(self.panel_window()));
        assert_eq!(self.stage().look_at(|host, _| host.is_held()), Some(false));
        // SAFETY: both only ask, about this thread.
        let (active, focus) = unsafe { (GetActiveWindow(), GetFocus()) };
        assert_ne!(active, self.panel_window().hwnd());
        assert_ne!(focus, self.panel_window().hwnd());
    }

    fn assert_nothing_shows(&self) {
        self.pass(SETTLE_MS);
        assert_eq!(self.notice(), None);
        assert!(!window::is_visible(self.panel_window()));
    }

    fn focus(&self, wish: FocusEffect) {
        self.stage().ask(Ask::Do(Effect::Focus(wish)));
    }

    fn offers_downloads(&self, on: bool) {
        self.stage().ask(Ask::Settings(Box::new(move |settings| {
            settings.general.offer_downloads = on;
        })));
    }
}

#[test]
fn a_question_comes_by_itself_and_leaves_without_an_answer() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-question");
        let question = app.put_a_question();
        app.assert_small_without_focus();
        assert_eq!(app.notice(), Some(Seen::Question));
        assert!(app.shows(DISMISS));
        let wait = app.stage().timer().unwrap() - app.now_ms();
        assert!(wait <= QUESTION_NOTICE_MS && wait > QUESTION_NOTICE_MS - 2 * SETTLE_MS);
        app.let_it_leave();
        assert_eq!(app.state(), State::Hidden);
        assert!(app.is_pending(question), "leaving is no answer");
        app.clock.advance_ms(2 * MINUTE_MS);
        app.assert_nothing_shows();
        assert!(!app.is_pending(question));
        app.assert_asleep();
    });
}

#[test]
fn a_press_on_a_question_opens_its_page_and_answers_nothing() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-question-press");
        let question = app.put_a_question();
        app.pass(SETTLE_MS);
        app.press_on(NOTCH);
        assert_eq!(app.state(), State::Open);
        assert_eq!(app.page(), Some(Page::Ai));
        assert_eq!(app.notice(), None);
        assert!(app.is_pending(question));
        app.leave();
        // Seen is seen.
        app.assert_nothing_shows();
    });
}

#[test]
fn what_waits_for_the_end_of_a_session_comes_one_after_the_other() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-focus");
        app.focus(FocusEffect::Start(25 * MINUTE_MS));
        app.put_a_question();
        app.download("a.pdf");
        app.rest(Duration::from_millis(2_500));
        app.assert_nothing_shows();

        app.focus(FocusEffect::Stop);
        app.assert_small_without_focus();
        assert_eq!(app.notice(), Some(Seen::Question));
        app.let_it_leave();
        app.assert_small_without_focus();
        assert_eq!(app.notice(), Some(Seen::Download));
        app.let_it_leave();
        app.assert_nothing_shows();
    });
}

#[test]
fn full_screen_keeps_everything_away() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-full-screen");
        app.running.panel().full_screen(true);
        app.put_a_question();
        app.download("a.pdf");
        app.rest(Duration::from_millis(2_500));
        app.assert_nothing_shows();
        // A film of two hours later neither is news.
        app.clock.advance_ms(120 * MINUTE_MS);
        let now = app.now_ms();
        app.ring_at_most(now);
        app.running.panel().full_screen(false);
        app.assert_nothing_shows();
        app.assert_asleep();
    });
}

#[test]
fn full_screen_takes_away_what_shows() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-covered");
        app.put_a_question();
        app.assert_small_without_focus();
        app.running.panel().full_screen(true);
        app.pass(SETTLE_MS);
        assert!(!window::is_visible(app.panel_window()));
        assert_eq!(app.notice(), None);
        app.running.panel().full_screen(false);
        app.assert_nothing_shows();
    });
}

#[test]
fn a_download_is_offered_only_when_it_is_done() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-partial");
        let part = app.downloads().join("a.png.part");
        std::fs::write(&part, "half").unwrap();
        std::fs::create_dir(app.downloads().join("folder")).unwrap();
        app.rest(Duration::from_millis(2_500));
        app.assert_nothing_shows();
        app.assert_asleep();

        let done = app.downloads().join("a.png");
        std::fs::rename(part, &done).unwrap();
        app.until(|app| app.notice() == Some(Seen::Download));
        app.assert_small_without_focus();
        assert!(app.shows(OPEN) && app.shows(KEEP) && app.shows(CONVERT));
        assert_eq!(app.fakes().opener.opened(), []);
        app.let_it_leave();
        assert_eq!(app.state(), State::Hidden);
        app.assert_asleep();
        assert!(done.exists());
    });
}

#[test]
fn a_press_opens_keeps_or_converts_the_download() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-press");
        let offered = |name: &str| {
            let file = app.download(name);
            app.until(|app| app.notice() == Some(Seen::Download));
            app.pass(SETTLE_MS);
            file
        };
        let file = offered("een.txt");
        app.click(OPEN);
        app.until(|app| !app.fakes().opener.opened().is_empty());
        assert_eq!(app.fakes().opener.opened(), [Opened::File(file)]);
        app.pass(5_000);
        assert_eq!(app.state(), State::Hidden);

        let file = offered("twee.txt");
        app.click(KEEP);
        app.until(|app| app.kept().iter().any(|(_, kept)| *kept == file));
        // Keeping asks nothing more of the user.
        app.pass(5_000);
        assert_eq!(app.state(), State::Hidden);

        let file = offered("drie.png");
        app.press_on(CONVERT);
        assert_eq!(app.page(), Some(Page::Tray));
        assert_eq!(app.view(), View::Convert);
        assert!(app.to_convert().contains(&file));
        app.leave();
    });
}

#[test]
fn many_at_once_are_one_offer_about_the_newest() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-many");
        app.running.panel().full_screen(true);
        for name in ["a.pdf", "b.pdf", "c.pdf"] {
            app.download(name);
        }
        app.rest(Duration::from_millis(3_000));
        app.running.panel().full_screen(false);
        app.assert_small_without_focus();
        let is_newest = app.look(|_, cx| match cx.models.notice {
            Some(Notice::Download { name, .. }) => name == "c.pdf",
            _ => false,
        });
        assert!(is_newest);
        app.let_it_leave();
        app.assert_nothing_shows();
    });
}

#[test]
fn three_times_waved_away_stops_the_offer_until_it_is_cleared() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-dismissed");
        let stored = || {
            let file = app.profile.data_dir().join(DISMISSALS);
            std::fs::read_to_string(file).unwrap_or_default()
        };
        for name in ["a.pdf", "b.pdf", "c.pdf"] {
            app.download(name);
            app.until(|app| app.notice() == Some(Seen::Download));
            app.pass(SETTLE_MS);
            app.click(DISMISS);
            app.pass(5_000);
            assert_eq!(app.state(), State::Hidden);
        }
        assert!(stored().contains("download"));
        assert!(!stored().contains("pdf"), "names of files are not kept");
        app.download("d.pdf");
        app.rest(Duration::from_millis(2_500));
        app.assert_nothing_shows();

        app.clear_habits();
        assert!(!stored().contains("download"));
        app.download("e.pdf");
        app.until(|app| app.notice() == Some(Seen::Download));
    });
}

#[test]
fn switched_off_the_folder_is_not_followed() {
    // The handles are counted, which are those of the whole process.
    alone_on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-switch");
        let handles = || Usage::now().unwrap().handles;
        let lets_go = (0..5).any(|_| {
            app.offers_downloads(true);
            let on = handles();
            app.offers_downloads(false);
            on - handles() >= 3
        });
        assert!(lets_go, "the folder, its thread and the word to stop");
        app.download("a.pdf");
        app.rest(Duration::from_millis(2_500));
        app.assert_nothing_shows();
        app.assert_asleep();

        app.offers_downloads(true);
        app.download("b.pdf");
        app.until(|app| app.notice() == Some(Seen::Download));
    });
}

#[test]
fn the_nudge_shows_during_the_session_but_not_in_full_screen() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("notice-nudge");
        let in_front = |raw, process: &str| {
            app.fakes().front.put(Some(FrontWindow {
                window: WindowId::from_raw(raw),
                process: format!("{process}.exe"),
                window_class: "Sample".to_owned(),
            }));
            app.deliver(message::FOREGROUND, 0, 0);
        };
        in_front(7, "sample");
        app.focus(FocusEffect::Start(90 * MINUTE_MS));
        in_front(8, DISTRACTING_APPS[0]);
        let start = app.now_ms();
        app.ring_at_most(start + NUDGE_AFTER_MS);
        app.assert_small_without_focus();
        assert_eq!(app.notice(), Some(Seen::Nudge));
        assert!(app.shows(BACK) && app.shows(DISMISS));

        // Back at work it has done its job.
        in_front(7, "sample");
        app.pass(5_000);
        app.assert_nothing_shows();

        app.running.panel().full_screen(true);
        in_front(8, DISTRACTING_APPS[0]);
        app.clock.advance_ms(30 * MINUTE_MS);
        let now = app.now_ms();
        app.ring_at_most(now);
        app.assert_nothing_shows();
    });
}
