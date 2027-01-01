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
use notch::platform::display::{self, Monitor};
use notch::platform::px::{PxPoint, PxRect};
use notch::platform::window::{self, Button, Message, PointerEvent};
use notch::settings::home::{Layout, Widget};
use notch::settings_window::apply::Outcome;
use notch::settings_window::{Delegate, Model, Section, SettingsEffect, SettingsWindow};
use notch::storage::DataDir;
use notch::ui::Id;

/// The numbers Windows sends about the frame of a window, and the answers
/// it understands.
const WM_SETTINGCHANGE: u32 = 0x001A;
const WM_NCHITTEST: u32 = 0x0084;
const WM_NCACTIVATE: u32 = 0x0086;
const WM_NCMOUSEMOVE: u32 = 0x00A0;
const WM_NCLBUTTONDOWN: u32 = 0x00A1;
const WM_SYSCOMMAND: u32 = 0x0112;
const HTCLIENT: isize = 1;
const HTCAPTION: isize = 2;
const HTMINBUTTON: isize = 8;
const HTMAXBUTTON: isize = 9;
const HTLEFT: isize = 10;
const HTTOP: isize = 12;
const HTTOPRIGHT: isize = 14;
const HTBOTTOMRIGHT: isize = 17;
const HTCLOSE: isize = 20;
const SC_KEYMENU: usize = 0xF100;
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

fn desk() -> Rc<ScriptedDesk> {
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
    create_on(desk(), app, class, data, first_run)
}

fn create_on(
    desk: Rc<dyn Desk>,
    app: &Rc<App>,
    class: &str,
    data: &Folder,
    first_run: bool,
) -> SettingsWindow {
    let delegate = Rc::clone(app) as Rc<dyn Delegate>;
    let dir = DataDir::new(data.0.clone());
    let window = SettingsWindow::create(class, delegate, desk, dir, first_run).unwrap();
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
fn a_widget_chosen_for_a_second_place_changes_places() {
    on_hidden_desktop(|| {
        let data = Folder::new("window-home");
        let app = Rc::new(App::default());
        let window = create(&app, "notch-settings-home", &data, false);
        click(&window, Id::new("settings.side").item(2));
        assert_eq!(window.section(), Some(Section::Home));
        let choice = |at: u64, widget: Widget| {
            let n = Widget::ALL.iter().position(|one| *one == widget).unwrap();
            Id::new("settings.home.place").item(at).item(n as u64)
        };
        // The places are only asked for once the user chooses them.
        assert!(window.centre(choice(0, Widget::Calendar)).is_none());
        click(&window, Id::new("settings.home.layout").item(1));
        click(&window, choice(0, Widget::Calendar));
        let model = app.model.borrow();
        assert_eq!(model.settings.home.layout, Layout::Fixed);
        assert_eq!(
            model.settings.home.places(),
            [Widget::Calendar, Widget::Music, Widget::Now]
        );
    });
}

#[test]
fn keys_and_characters_reach_the_window() {
    on_hidden_desktop(|| {
        let data = Folder::new("window-keys");
        let app = Rc::new(App::default());
        let window = create(&app, "notch-settings-keys", &data, false);
        click(&window, Id::new("settings.side").item(4));
        assert_eq!(window.section(), Some(Section::Calendar));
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

const MINIMIZE: Id = Id::new("bar.minimize");
const MAXIMIZE: Id = Id::new("bar.maximize");
const CLOSE: Id = Id::new("bar.close");

/// The pixel of the desktop in the middle of an element.
fn on_desktop(window: &SettingsWindow, element: Id) -> PxPoint {
    let (x, y) = window.centre(element).unwrap();
    let origin = app_window::inside_origin(window.id());
    PxPoint::new(origin.x + x, origin.y + y)
}

/// Clicks a button of the title bar as Windows reports it: the press as
/// one on the frame, the rest to the window that took the pointer.
fn click_bar(window: &SettingsWindow, element: Id, code: isize) {
    let at = on_desktop(window, element);
    assert_eq!(
        app_window::send_at(window.id(), WM_NCHITTEST, 0, at),
        code,
        "{at:?}"
    );
    for message in [WM_NCMOUSEMOVE, WM_NCLBUTTONDOWN] {
        app_window::send_at(window.id(), message, code as usize, at);
    }
    let (x, y) = window.centre(element).unwrap();
    let up = PointerEvent::Released(Button::Primary);
    window::send(window.id(), Message::Pointer(up, PxPoint::new(x, y)));
    pump();
}

#[test]
fn the_buttons_of_the_title_bar_do_what_they_do_on_any_window() {
    on_hidden_desktop(|| {
        let data = Folder::new("window-bar");
        let app = Rc::new(App::default());
        let window = create(&app, "notch-settings-bar", &data, false);
        let id = window.id();
        let usual = app_window::placement(id).unwrap();
        assert!(!app_window::is_maximized(id));

        click_bar(&window, MAXIMIZE, HTMAXBUTTON);
        assert!(app_window::is_maximized(id));
        // Nothing of it lies outside the display, and the top is not cut.
        let origin = app_window::inside_origin(id);
        let work = display::primary_monitor().unwrap().work;
        // Two pixels are left for a taskbar that hides, if there is one.
        let free = |from: i32, to: i32| (0..=2).contains(&(to - from));
        let size = app_window::inside(id);
        assert!(free(work.left, origin.x), "{origin:?} {work:?}");
        assert!(free(work.top, origin.y), "{origin:?} {work:?}");
        assert!(free(origin.x + size.width, work.right), "{size:?} {work:?}");
        assert!(
            free(origin.y + size.height, work.bottom),
            "{size:?} {work:?}"
        );
        click_bar(&window, MAXIMIZE, HTMAXBUTTON);
        assert!(!app_window::is_maximized(id));
        assert_eq!(app_window::placement(id), Some(usual));

        click_bar(&window, MINIMIZE, HTMINBUTTON);
        assert!(app_window::is_minimized(id));
        app_window::command(id, app_window::Command::Restore);
        pump();
        assert!(!app_window::is_minimized(id));
        assert_eq!(app_window::placement(id), Some(usual));

        click_bar(&window, CLOSE, HTCLOSE);
        assert!(!window.is_open());
        assert!(app.asked.borrow().is_empty());
    });
}

#[test]
fn windows_is_told_what_lies_where() {
    on_hidden_desktop(|| {
        let data = Folder::new("window-hit");
        let app = Rc::new(App::default());
        let window = create(&app, "notch-settings-hit", &data, false);
        let id = window.id();
        let origin = app_window::inside_origin(id);
        let size = app_window::inside(id);
        let hit = |x: i32, y: i32| {
            let at = PxPoint::new(origin.x + x, origin.y + y);
            app_window::send_at(id, WM_NCHITTEST, 0, at)
        };
        assert_eq!(hit(size.width / 2, 20), HTCAPTION);
        assert_eq!(hit(size.width / 2, 1), HTTOP);
        assert_eq!(hit(size.width - 1, 0), HTTOPRIGHT);
        assert_eq!(hit(size.width / 2, size.height / 2), HTCLIENT);
        // The edges Windows kept lie just outside what is drawn.
        assert_eq!(hit(-2, size.height / 2), HTLEFT);
        assert_eq!(hit(size.width + 2, size.height + 2), HTBOTTOMRIGHT);
    });
}

#[test]
fn light_and_dark_follow_windows_while_it_is_open() {
    on_hidden_desktop(|| {
        let data = Folder::new("window-light");
        let app = Rc::new(App::default());
        let desk = desk();
        let shared = Rc::clone(&desk) as Rc<dyn Desk>;
        let window = create_on(shared, &app, "notch-settings-light", &data, false);
        let corner = || {
            let size = app_window::inside(window.id());
            window.pixel(size.width - 4, size.height - 4).unwrap()
        };
        let dark = corner();
        desk.light_apps.set(true);
        app_window::send_key(window.id(), WM_SETTINGCHANGE, 0);
        pump();
        let light = corner();
        let sum = |[r, g, b]: [u8; 3]| u32::from(r) + u32::from(g) + u32::from(b);
        assert!(sum(dark) < 150, "{dark:?}");
        assert!(sum(light) > 650, "{light:?}");
        desk.light_apps.set(false);
        app_window::send_key(window.id(), WM_SETTINGCHANGE, 0);
        pump();
        assert_eq!(corner(), dark);

        // The choice of the user goes before Windows, in the next frame.
        click(&window, Id::new("settings.side").item(1));
        click(&window, Id::new("settings.colours").item(1));
        assert_eq!(corner(), light);
        click(&window, Id::new("settings.colours").item(2));
        desk.light_apps.set(true);
        app_window::send_key(window.id(), WM_SETTINGCHANGE, 0);
        pump();
        assert_eq!(corner(), dark);
    });
}

#[test]
fn it_dims_when_another_window_is_used_and_alt_leaves_it_awake() {
    on_hidden_desktop(|| {
        let data = Folder::new("window-dim");
        let app = Rc::new(App::default());
        let window = create(&app, "notch-settings-dim", &data, false);
        let (x, y) = window.centre(MINIMIZE).unwrap();
        // The line on the button is as high as the middle of the bar.
        let brightest = || {
            let rows = (y - 1)..=(y + 1);
            let red = rows.filter_map(|row| window.pixel(x, row)).map(|[r, ..]| r);
            red.max().unwrap()
        };
        app_window::send_key(window.id(), WM_NCACTIVATE, 1);
        pump();
        let active = brightest();
        app_window::send_key(window.id(), WM_NCACTIVATE, 0);
        pump();
        assert!(brightest() < active, "{} {active}", brightest());

        // Alt or F10 by itself: without an answer this would wait in a
        // menu that is not there, and the test would never end.
        app_window::send_key(window.id(), WM_SYSCOMMAND, SC_KEYMENU);
        key(&window, 0x1B);
        assert!(!window.is_open());
    });
}
