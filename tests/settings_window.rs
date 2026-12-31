//! The real settings window, on a desktop of its own that nobody sees,
//! worked by window messages. What it asks for goes to a made-up app.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use notch::dev::desktop::IsolatedDesktop;
use notch::panel::desk::{Desk, ScriptedDesk};
use notch::platform::app_window;
use notch::platform::display::Monitor;
use notch::platform::px::{PxPoint, PxRect};
use notch::platform::window::{self, Button, Message, PointerEvent};
use notch::settings_window::apply::Outcome;
use notch::settings_window::{Delegate, Model, Section, SettingsEffect, SettingsWindow};
use notch::storage::DataDir;
use notch::ui::Id;

const WM_KEYDOWN: u32 = 0x0100;
const WM_CHAR: u32 = 0x0102;

/// Applies changed settings to its model and writes down what was asked.
#[derive(Default)]
struct App {
    model: RefCell<Model>,
    asked: RefCell<Vec<SettingsEffect>>,
}

impl Delegate for App {
    fn model(&self) -> Model {
        self.model.borrow().clone()
    }

    fn carry(&self, effect: SettingsEffect) -> Outcome {
        if let SettingsEffect::Change(settings) = &effect {
            self.model.borrow_mut().settings = (**settings).clone();
        }
        self.asked.borrow_mut().push(effect);
        Outcome::default()
    }

    fn paste(&self) -> Option<String> {
        Some("https://example.com/pasted.ics".to_owned())
    }
}

fn desk() -> Rc<dyn Desk> {
    let bounds = PxRect::new(0, 0, 1920, 1080);
    Rc::new(ScriptedDesk::with(Monitor {
        bounds,
        work: bounds,
        dpi: 96,
    }))
}

struct Folder(PathBuf);

impl Folder {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/test-data")
            .join(format!("{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn create(app: &Rc<App>, class: &str, data: &Folder, first_run: bool) -> SettingsWindow {
    let delegate = Rc::clone(app) as Rc<dyn Delegate>;
    let dir = DataDir::new(data.0.clone());
    let window = SettingsWindow::create(class, delegate, desk(), dir, first_run).unwrap();
    window.show();
    pump();
    window
}

fn pump() {
    for _ in 0..5 {
        assert_eq!(window::pump(), None);
    }
}

fn click(window: &SettingsWindow, element: Id) {
    let (x, y) = window.centre(element).unwrap();
    let at = PxPoint::new(x, y);
    for event in [
        PointerEvent::Pressed(Button::Primary),
        PointerEvent::Released(Button::Primary),
    ] {
        window::send(window.id(), Message::Pointer(event, at));
    }
    pump();
}

fn key(window: &SettingsWindow, code: usize) {
    app_window::send_key(window.id(), WM_KEYDOWN, code);
    pump();
}

fn on_hidden_desktop(work: impl FnOnce() + Send) {
    let desktop = IsolatedDesktop::create().unwrap();
    desktop.run(work).unwrap();
}

#[test]
fn the_window_is_drawn_clicked_and_closed_and_remembers_its_place() {
    on_hidden_desktop(|| {
        let data = Folder::new("window-place");
        let app = Rc::new(App::default());
        let window = create(&app, "notch-settings-place", &data, false);
        assert!(window.is_open());
        assert_eq!(window.section(), Some(Section::General));
        assert_eq!(window.reader_name(), "Instellingen");
        let side = Id::new("settings.side");
        click(&window, side.item(1));
        assert_eq!(window.section(), Some(Section::Appearance));
        // Two choices: automatic and solid.
        click(&window, Id::new("settings.surface").item(1));
        assert_eq!(
            app.model.borrow().settings.appearance.surface.code(),
            "solid"
        );

        let place = app_window::placement(window.id()).unwrap();
        window::send(window.id(), Message::Close);
        assert!(!window.is_open());
        drop(window);

        let again = create(&app, "notch-settings-place", &data, false);
        assert_eq!(app_window::placement(again.id()), Some(place));
    });
}

#[test]
fn keys_and_characters_reach_the_window() {
    on_hidden_desktop(|| {
        let data = Folder::new("window-keys");
        let app = Rc::new(App::default());
        let window = create(&app, "notch-settings-keys", &data, false);
        click(&window, Id::new("settings.side").item(3));
        click(&window, Id::new("settings.field.link"));
        for unit in "https://example.com/a.ics".encode_utf16() {
            app_window::send_key(window.id(), WM_CHAR, usize::from(unit));
        }
        pump();
        // Enter adds the calendar, Escape closes.
        key(&window, 0x0D);
        assert!(matches!(
            app.asked.borrow().last(),
            Some(SettingsEffect::AddCalendar { .. })
        ));
        key(&window, 0x1B);
        assert!(!window.is_open());
    });
}

#[test]
fn a_closed_first_run_is_stored_as_seen() {
    on_hidden_desktop(|| {
        let data = Folder::new("window-first");
        let app = Rc::new(App::default());
        let window = create(&app, "notch-settings-first", &data, true);
        assert!(window.centre(Id::new("first.next")).is_some());
        window::send(window.id(), Message::Close);
        assert!(app.model.borrow().settings.general.first_run_done);
        assert!(!window.is_open());
    });
}
