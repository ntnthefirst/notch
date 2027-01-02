//! The window with the settings and the first run, on the running app: what
//! is switched in it reaches the fakes of the test profile.

use std::rc::Rc;

use notch::app::parts::settings::shown;
use notch::clipboard::port::fake::{Clip, Event};
use notch::dev::usage::Usage;
use notch::pages::mail::State;
use notch::platform::app_window;
use notch::platform::message::{Axis, Button, Message, PointerEvent};
use notch::platform::px::PxPoint;
use notch::platform::window::{self, WindowId};
use notch::settings::appearance::{Bubble, Surface};
use notch::settings::pages::Page;
use notch::settings::{Settings, store};
use notch::settings_window::SettingsWindow;
use notch::smart::front::FrontWindow;
use notch::storage::DataDir;
use notch::ui::Id;
use windows::Win32::UI::Input::KeyboardAndMouse::{SetKeyboardState, VK_CONTROL};

use crate::support::{App, alone_on_a_hidden_desktop, on_a_hidden_desktop};

const SIDE: Id = Id::new("settings.side");
const GENERAL: u64 = 0;
const APPEARANCE: u64 = 1;
const CALENDAR: u64 = 4;
const MAIL: u64 = 5;
const PRIVACY: u64 = 9;
const WM_KEYDOWN: u32 = 0x0100;
const WM_CHAR: u32 = 0x0102;
const ENTER: usize = 0x0D;
const VK_V: usize = 0x56;

impl App {
    /// The app on a PC where it has never run: the first run is due.
    fn first_time(test: &str) -> Self {
        let mut settings = Settings::default();
        settings.updates.automatic = false;
        Self::build_with(test, false, settings)
    }

    /// Clears what was learned, in the window with the settings.
    pub fn clear_habits(&self) {
        let window = self.open_settings();
        self.click_in(&window, SIDE.item(PRIVACY));
        let habits = Id::new("settings.privacy.habits");
        self.scroll_down_to(&window, habits);
        self.click_in(&window, habits);
        self.click_in(&window, Id::new("settings.privacy.sure"));
        let id = window.id();
        drop(window);
        close(self, id);
    }

    /// Adds a calendar by pasting its link in the window with the settings.
    pub fn paste_a_calendar(&self) -> Rc<SettingsWindow> {
        let window = self.open_settings();
        let link = Clip::text("https://example.com/pasted.ics");
        self.fakes().clipboard.copy(link);
        self.click_in(&window, SIDE.item(CALENDAR));
        self.click_in(&window, Id::new("settings.field.name"));
        type_text(self, window.id(), "Work");
        self.click_in(&window, Id::new("settings.field.link"));
        press_ctrl(self, window.id(), VK_V);
        app_window::send_key(window.id(), WM_KEYDOWN, ENTER);
        self.settle();
        window
    }

    /// The settings window, opened as the tray menu opens it.
    pub(crate) fn open_settings(&self) -> Rc<SettingsWindow> {
        assert!(self.stage().show_settings(None));
        let window = shown().unwrap();
        self.settle();
        window
    }

    pub(crate) fn settle(&self) {
        for _ in 0..5 {
            assert_eq!(window::pump(), None);
        }
    }

    pub(crate) fn click_in(&self, window: &SettingsWindow, element: Id) {
        let Some((x, y)) = window.centre(element) else {
            panic!("not on screen: {element:?}");
        };
        for event in [
            PointerEvent::Pressed(Button::Primary),
            PointerEvent::Released(Button::Primary),
        ] {
            window::send(window.id(), Message::Pointer(event, PxPoint::new(x, y)));
        }
        self.settle();
    }

    /// Turns the wheel over the section until `element` is well in view.
    fn scroll_down_to(&self, window: &SettingsWindow, element: Id) {
        const NOTCH: i32 = -120;
        // Below the middle, where half a row may still be cut off.
        const LOW: i32 = 500;
        // In screen places: over the section of the window in the middle.
        let over = PxPoint::new(1060, 540);
        for _ in 0..40 {
            if window.centre(element).is_some_and(|(_, y)| y < LOW) {
                return;
            }
            let turn = Message::Wheel(Axis::Vertical, NOTCH, over);
            window::send(window.id(), turn);
            self.settle();
        }
    }

    pub(crate) fn stored_settings(&self) -> Settings {
        let data = DataDir::new(self.profile.data_dir().to_owned());
        store::load(&data).value.settings().clone()
    }
}

pub(crate) fn close(app: &App, window: WindowId) {
    window::send(window, Message::Close);
    app.settle();
}

fn type_text(app: &App, window: WindowId, text: &str) {
    for unit in text.encode_utf16() {
        app_window::send_key(window, WM_CHAR, usize::from(unit));
    }
    app.settle();
}

/// A key with Ctrl held. The state of the keys is set for this thread
/// alone, which is on the hidden desktop.
fn press_ctrl(app: &App, window: WindowId, key: usize) {
    let mut held = [0u8; 256];
    held[usize::from(VK_CONTROL.0)] = 0x80;
    // SAFETY: the array has the 256 entries the call reads.
    unsafe { SetKeyboardState(&held) }.unwrap();
    app_window::send_key(window, WM_KEYDOWN, key);
    // SAFETY: as above.
    unsafe { SetKeyboardState(&[0; 256]) }.unwrap();
    app.settle();
}

#[test]
fn the_first_run_shows_once() {
    on_a_hidden_desktop(|| {
        let app = App::first_time("settings-first");
        app.until(|_| shown().is_some());
        app.settle();
        let window = shown().unwrap();
        assert!(window.centre(Id::new("first.next")).is_some());
        let id = window.id();
        drop(window);
        close(&app, id);
        // Closing counts as seen, and nothing of the window is kept.
        assert!(app.stored_settings().general.first_run_done);
        assert!(shown().is_none());

        let again = app.open_settings();
        assert_eq!(again.centre(Id::new("first.next")), None);
        assert!(again.centre(SIDE.item(GENERAL)).is_some());
        app.assert_asleep();
    });
}

#[test]
fn a_switch_applies_at_once_and_reaches_its_port() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("settings-switch");
        let window = app.open_settings();
        assert_eq!(app.fakes().run_key.names(), Vec::<String>::new());

        app.click_in(&window, Id::new("settings.start"));
        assert_eq!(app.fakes().run_key.names().len(), 1);
        assert!(app.stored_settings().general.start_with_windows);

        app.click_in(&window, Id::new("settings.explorer"));
        assert!(!app.fakes().classes.paths().is_empty());

        app.click_in(&window, SIDE.item(APPEARANCE));
        app.click_in(&window, Id::new("settings.surface").item(1));
        assert_eq!(app.stored_settings().appearance.surface, Surface::Solid);
        app.click_in(&window, Id::new("settings.bubble").item(1));
        assert_eq!(app.stored_settings().appearance.bubble, Bubble::Blue);

        // Switching off takes away exactly what was added.
        app.click_in(&window, SIDE.item(GENERAL));
        app.click_in(&window, Id::new("settings.start"));
        assert_eq!(app.fakes().run_key.names(), Vec::<String>::new());
    });
}

#[test]
fn a_port_that_fails_leaves_the_switch_off() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("settings-refused");
        app.fakes().classes.fail_with(Some(5));
        let window = app.open_settings();
        app.click_in(&window, Id::new("settings.explorer"));
        assert!(!app.stored_settings().general.explorer_menu);
        assert!(window.is_open());
    });
}

#[test]
fn what_was_learned_is_cleared_and_a_link_can_be_pasted() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("settings-privacy");
        app.fakes().front.put(Some(FrontWindow {
            window: notch::smart::front::WindowId::from_raw(7),
            process: "sample.exe".to_owned(),
            window_class: "Sample".to_owned(),
        }));
        app.open(Page::Calendar);
        app.leave();
        let habits = app.profile.data_dir().join("habits.txt");
        let learned = std::fs::read_to_string(&habits).unwrap();
        assert!(learned.contains("sample"));
        app.clear_habits();
        let learned = std::fs::read_to_string(&habits).unwrap();
        assert!(!learned.contains("sample"));

        let window = app.paste_a_calendar();
        assert!(
            app.fakes()
                .clipboard
                .take_events()
                .contains(&Event::ReadText)
        );
        // The calendar is there, with its buttons.
        let added = (0..4).any(|n| {
            let edit = Id::new("settings.calendar.edit").item(n);
            window.centre(edit).is_some()
        });
        assert!(added);
    });
}

#[test]
fn a_mail_account_is_added_tried_and_removed() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("settings-mail");
        let window = app.open_settings();
        app.click_in(&window, SIDE.item(MAIL));
        app.click_in(&window, Id::new("settings.field.mail-address"));
        type_text(&app, window.id(), "robin@gmail.com");
        app.click_in(&window, Id::new("settings.field.mail-password"));
        type_text(&app, window.id(), "geheim");
        app_window::send_key(window.id(), WM_KEYDOWN, ENTER);
        // Whether the password is right shows here, without the page.
        app.until(|app| app.look(|_, cx| cx.models.mail.is_some()));
        app.until(|app| app.look(|_, cx| cx.models.mail.unwrap().state == State::Ready));
        assert_eq!(app.fakes().dial.dialled(), ["imap.gmail.com"]);
        let file = app.profile.data_dir().join("mail/accounts.json");
        assert!(!std::fs::read_to_string(&file).unwrap().contains("geheim"));

        app.settle();
        app.click_in(&window, Id::new("settings.mail.remove").item(1));
        app.click_in(&window, Id::new("settings.mail.sure").item(1));
        app.until(|app| app.look(|_, cx| cx.models.mail.is_none()));
        assert!(!std::fs::read_to_string(&file).unwrap().contains("robin"));
        app.until(|app| app.fakes().dial.open() == 0);
    });
}

/// Whether fifty openings of the window give back what they took.
fn one_round(app: &App) -> bool {
    let before = Usage::now().unwrap();
    for _ in 0..50 {
        let window = app.open_settings();
        let id = window.id();
        drop(window);
        close(app, id);
        assert!(shown().is_none());
    }
    let after = Usage::now().unwrap();
    println!("window: {before:?} -> {after:?}");
    after.user_objects <= before.user_objects
        && after.gdi_objects <= before.gdi_objects
        && after.handles <= before.handles
}

#[test]
fn the_window_gives_back_what_it_takes() {
    // The counts are of the whole process: no other test may be at work.
    alone_on_a_hidden_desktop(|| {
        let app = App::with_pages("settings-rounds");
        one_round(&app);
        // Windows adds a thread of its own now and then, so one round of
        // a few without growth tells it apart from a leak.
        assert!((0..4).any(|_| one_round(&app)));
    });
}
