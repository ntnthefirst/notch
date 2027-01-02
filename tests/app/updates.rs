//! A newer version, from the look to the moment the app ends for it. The
//! internet is a script, and the program that is replaced is a file below
//! the test profile.

use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use notch::app::parts::settings::shown;
use notch::net::Response;
use notch::net::testing::{ok, status};
use notch::panel::clock::Clock;
use notch::platform::message::{Button, Message, PointerEvent};
use notch::platform::px::PxPoint;
use notch::platform::service_window::{message, timer};
use notch::platform::window;
use notch::ports::FAKE_PROGRAM;
use notch::settings::Settings;
use notch::settings::pages::Page;
use notch::settings_window::Section;
use notch::theme::updates::{FIRST_LOOK_MS, LOOK_EVERY_MS};
use notch::tray::Command;
use notch::tray::fake::Call;
use notch::ui::Id;
use notch::updates::program::made_up_head;
use notch::updates::testing::answer;
use windows::Win32::UI::WindowsAndMessaging::WM_CONTEXTMENU;

use crate::support::{App, on_a_hidden_desktop};

const ABOUT: Id = Id::new("settings.about");
const GEAR: Id = Id::new("corner").child("settings");
/// Long enough for a busy machine; no test that passes waits for it.
const PATIENCE: Duration = Duration::from_secs(60);

impl App {
    /// The app that looks for a newer version by itself.
    fn looking(test: &str) -> Self {
        let mut settings = Settings::default();
        settings.general.first_run_done = true;
        Self::build_with(test, false, settings)
    }

    /// GitHub has this version, for one look.
    fn finds(&self, version: &str, program: &[u8]) {
        let answer = answer(version, program).unwrap();
        self.fakes().network.answer(ok(&answer));
    }

    fn knows_newer(&self) -> bool {
        self.look(|_, cx| cx.models.newer_version)
    }

    fn looks(&self) -> usize {
        self.fakes().network.asked().len()
    }

    /// Opens what the settings tell about the version, through the menu
    /// of the tray icon.
    fn open_about(&self) {
        self.fakes().tray.pick(Some(Command::Update));
        self.deliver(message::TRAY, 0, WM_CONTEXTMENU as isize);
        self.settle();
        assert_eq!(shown().unwrap().section(), Some(Section::About));
    }

    fn offers_newer_in_the_tray(&self) -> bool {
        self.fakes().tray.pick(None);
        self.deliver(message::TRAY, 0, WM_CONTEXTMENU as isize);
        match self.fakes().tray.calls().last() {
            Some(Call::Choose(menu, _)) => menu.label(Command::Update).is_some(),
            _ => false,
        }
    }

    fn program_file(&self) -> PathBuf {
        let program = self.profile.data_dir().join(FAKE_PROGRAM);
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        program
    }
}

#[test]
fn the_button_looks_and_the_gear_and_the_tray_menu_tell_what_it_found() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("update-look");
        assert!(!app.offers_newer_in_the_tray());
        let window = app.open_settings();
        window.go(Section::About);
        app.settle();
        app.finds("99.0.0", &made_up_head());
        app.click_in(&window, ABOUT.child("look"));
        app.until(App::knows_newer);
        assert!(app.offers_newer_in_the_tray());
        // The button to install it is there, and nobody pressed it.
        app.settle();
        assert!(window.centre(ABOUT.child("install")).is_some());
        assert_eq!(app.looks(), 1);
        app.open(Page::Home);
        let name = app.look(|host, _| {
            let frame = host.kit().frame();
            frame.name(frame.get(GEAR).unwrap()).to_owned()
        });
        assert_eq!(name, "Instellingen, nieuwe versie");
        // And it is gone from both once there is nothing newer.
        app.finds("0.0.1", b"");
        app.click_in(&window, ABOUT.child("look"));
        app.until(|app| !app.knows_newer());
        assert!(!app.offers_newer_in_the_tray());
    });
}

#[test]
fn notch_looks_once_a_day_by_itself_and_installs_nothing() {
    on_a_hidden_desktop(|| {
        let app = App::looking("update-daily");
        let now = app.clock.now().millis();
        assert_eq!(app.stage().timer(), Some(now + FIRST_LOOK_MS));
        app.finds("99.0.0", b"");
        app.clock.advance_ms(FIRST_LOOK_MS);
        app.deliver(message::TIMER, timer::PARTS, 0);
        app.until(App::knows_newer);
        let now = app.clock.now().millis();
        app.until(|app| app.stage().timer() == Some(now + LOOK_EVERY_MS));
        assert_eq!(app.looks(), 1);
        // Nothing came up for it, and it is in the menu for who looks.
        assert!(!window::is_visible(app.panel_window()));
        app.open_about();
        // The switch ends it, and the button goes on working.
        let window = shown().unwrap();
        app.click_in(&window, ABOUT.child("automatic"));
        app.until(|app| app.stage().timer().is_none());
        assert!(!app.stored_settings().updates.automatic);
        app.finds("99.0.1", b"");
        app.click_in(&window, ABOUT.child("look"));
        app.until(|app| app.looks() == 2);
    });
}

#[test]
fn a_press_puts_the_new_version_in_place_and_ends_the_app_in_order() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("update-install");
        let program = app.program_file();
        fs::write(&program, b"old").unwrap();
        let new = made_up_head();
        app.finds("99.0.0", &new);
        let window = app.open_settings();
        window.go(Section::About);
        app.settle();
        app.click_in(&window, ABOUT.child("look"));
        app.until(App::knows_newer);
        app.settle();
        app.finds("99.0.0", &new);
        app.fakes().network.answer(Ok(Response {
            status: 200,
            body: new.clone(),
            ..Response::default()
        }));
        assert!(app.stage().take_successor().is_none());
        // Not through the helper, which wants the app to go on.
        let (x, y) = window.centre(ABOUT.child("install")).unwrap();
        for event in [
            PointerEvent::Pressed(Button::Primary),
            PointerEvent::Released(Button::Primary),
        ] {
            window::send(window.id(), Message::Pointer(event, PxPoint::new(x, y)));
        }
        // The window of the panel closes, which ends the message loop.
        let started = Instant::now();
        while window::pump() != Some(0) {
            assert!(started.elapsed() < PATIENCE, "the app went on");
            thread::sleep(Duration::from_millis(2));
        }
        let placed = app.stage().take_successor().unwrap();
        assert!(fs::read(placed.program()).unwrap() == new);
        assert_eq!(placed.program(), program);
        assert!(placed.undo());
        assert_eq!(fs::read(&program).unwrap(), b"old");
    });
}

#[test]
fn without_a_release_the_settings_say_so() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("update-none");
        app.fakes().network.answer(status(404));
        let window = app.open_settings();
        window.go(Section::About);
        app.settle();
        app.click_in(&window, ABOUT.child("look"));
        app.until(|app| app.looks() == 1);
        app.settle();
        assert!(!app.knows_newer());
        assert!(window.centre(ABOUT.child("look")).is_some());
    });
}
