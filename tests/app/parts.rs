//! The shortcuts, the tray icon and the watch for full-screen reach the
//! panel, and the panel reaches them.

use notch::fullscreen::{Owner, Rect, Window, WindowId};
use notch::hotkeys::Action;
use notch::panel::{self, PageIntent};
use notch::platform::service_window::message;
use notch::platform::window;
use notch::reveal::State;
use notch::settings::pages::Page;
use notch::strings::Lang;
use notch::tray::{Command, tooltip};
use windows::Win32::UI::Shell::NIN_SELECT;
use windows::Win32::UI::WindowsAndMessaging::WM_CONTEXTMENU;

use crate::support::{App, ON_EDGE, SETTLE_MS, mouse_reports_go_to, on_a_hidden_desktop};

const MONITOR: Rect = Rect::new(0, 0, 1920, 1080);
const VIDEO: WindowId = WindowId(1);
const EDITOR: WindowId = WindowId(2);

/// A borderless window of another program that takes all of the monitor.
fn video() -> Window {
    Window {
        id: VIDEO,
        root: VIDEO,
        client: MONITOR,
        monitor: MONITOR,
        visible: true,
        minimized: false,
        maximized: false,
        framed: false,
        cloaked: false,
        owner: Owner::Other,
    }
}

/// An ordinary window somewhere on the monitor.
fn editor() -> Window {
    Window {
        id: EDITOR,
        root: EDITOR,
        client: Rect::new(100, 131, 900, 700),
        framed: true,
        ..video()
    }
}

impl App {
    fn press(&self, action: Action) {
        self.deliver(message::HOTKEY, action.id() as usize, 0);
    }

    /// What the shell posts when something happens to the tray icon.
    fn tray(&self, event: u32) {
        self.deliver(message::TRAY, 0, event as isize);
    }

    fn tray_tooltip(&self) -> &'static str {
        self.fakes().tray.icon().unwrap().tooltip
    }
}

fn says(text: &str, hidden: bool) -> bool {
    [Lang::Nl, Lang::En]
        .iter()
        .any(|lang| tooltip(hidden, *lang) == text)
}

#[test]
fn the_shortcut_hides_the_panel_and_brings_it_back() {
    on_a_hidden_desktop(|| {
        let app = App::start("shortcut");
        // Claimed with the fake: no real shortcut is taken.
        assert_eq!(app.fakes().hotkeys.registered().len(), Action::ALL.len());
        // Nothing shows yet. The tray icon says so, and its menu offers to
        // show the notch, which is what the shortcut does now.
        assert!(says(app.tray_tooltip(), true));
        app.press(Action::Toggle);
        assert_eq!(app.state(), State::Small);
        assert!(says(app.tray_tooltip(), false));
        app.press(Action::Toggle);
        assert_eq!(app.state(), State::Tucked);
        assert!(says(app.tray_tooltip(), true));
        app.press(Action::Toggle);
        assert_eq!(app.state(), State::Small);
        assert!(says(app.tray_tooltip(), false));
    });
}

#[test]
fn the_shortcut_for_the_clipboard_opens_the_panel_on_that_page() {
    on_a_hidden_desktop(|| {
        let app = App::start("clipboard");
        app.press(Action::OpenClipboard);
        assert_eq!(app.state(), State::Open);
        assert_eq!(
            *app.heard.pages.borrow(),
            [PageIntent::Show(Page::Clipboard)]
        );
    });
}

#[test]
fn a_click_on_the_tray_icon_opens_the_panel_on_its_first_page() {
    on_a_hidden_desktop(|| {
        let app = App::start("tray-open");
        assert!(app.fakes().tray.icon().is_some());
        app.tray(NIN_SELECT);
        assert_eq!(app.state(), State::Open);
        assert_eq!(*app.heard.pages.borrow(), [PageIntent::Show(Page::Home)]);
    });
}

#[test]
fn the_tray_menu_hides_the_panel_and_quit_ends_the_app_in_order() {
    on_a_hidden_desktop(|| {
        let app = App::start("tray-menu");
        app.fakes().tray.pick(Some(Command::Toggle));
        app.tray(WM_CONTEXTMENU);
        assert_eq!(app.state(), State::Small);

        let fakes = app.fakes().clone();
        let (panel, service) = (app.profile.window_class().to_owned(), app.service_class());
        fakes.tray.pick(Some(Command::Quit));
        app.post(message::TRAY, 0, WM_CONTEXTMENU as isize);
        // The window of the panel closes, which ends the message loop.
        assert_eq!(window::pump(), Some(0));
        assert_eq!(window::find(&panel), None);
        // Whoever ran the loop now lets go of the rest.
        drop(app);
        assert_eq!(fakes.tray.icon(), None);
        assert_eq!(fakes.hotkeys.registered(), []);
        assert_eq!(window::find(&service), None);
    });
}

#[test]
fn a_full_screen_app_keeps_the_panel_away_until_it_ends() {
    on_a_hidden_desktop(|| {
        let app = App::start("full-screen");
        let screen = &app.fakes().screen;
        assert!(screen.is_listening());
        screen.put(video());
        screen.put(editor());
        screen.bring_forward(Some(VIDEO));
        app.deliver(message::FOREGROUND, 0, 0);
        assert_eq!(app.state(), State::Suppressed);
        // Nothing brings it out now.
        app.press(Action::Toggle);
        app.tray(NIN_SELECT);
        assert!(panel::reveal_running(app.profile.window_class()));
        assert_eq!(window::pump(), None);
        assert_eq!(app.state(), State::Suppressed);
        assert!(!window::is_visible(app.panel_window()));

        screen.bring_forward(Some(EDITOR));
        app.deliver(message::FOREGROUND, 0, 0);
        assert_eq!(app.state(), State::Hidden);
        app.press(Action::Toggle);
        assert_eq!(app.state(), State::Small);
    });
}

#[test]
fn a_window_that_went_full_screen_unseen_is_found_before_the_panel_shows() {
    // Windows does not announce every window that turns full-screen. The
    // app looks again at the moment the panel is about to come out.
    /// One way in which the panel is asked to come out.
    type Way = fn(&App);
    let ways: [(&str, Way); 4] = [
        ("unseen-shortcut", |app| app.press(Action::Toggle)),
        ("unseen-tray", |app| app.tray(NIN_SELECT)),
        ("unseen-second-start", |app| {
            assert!(panel::reveal_running(app.profile.window_class()));
            assert_eq!(window::pump(), None);
        }),
        ("unseen-edge", |app| {
            app.point_at(ON_EDGE);
            app.pass(SETTLE_MS);
        }),
    ];
    for (name, way) in ways {
        on_a_hidden_desktop(move || {
            let app = App::start(name);
            app.fakes().screen.put(video());
            app.fakes().screen.bring_forward(Some(VIDEO));
            assert_eq!(app.state(), State::Hidden, "{name}");
            way(&app);
            assert_eq!(app.state(), State::Suppressed, "{name}");
            assert!(!window::is_visible(app.panel_window()), "{name}");
        });
    }
}

#[test]
fn a_panel_kept_away_at_the_edge_leaves_the_mouse_alone() {
    // The full-screen window is found in the middle of what the panel does
    // on arriving at the edge, which ends with asking for the reports of
    // the mouse. Being kept away has to come after that, not before: or
    // the panel would hear every move of the mouse for as long as a game
    // fills the screen.
    on_a_hidden_desktop(|| {
        let app = App::start("kept-away-quiet");
        app.fakes().screen.put(video());
        app.fakes().screen.bring_forward(Some(VIDEO));
        app.point_at(ON_EDGE);
        assert_eq!(app.state(), State::Suppressed);
        assert!(!mouse_reports_go_to(app.panel_window()));
    });
}

#[test]
fn a_second_start_brings_out_the_notch() {
    on_a_hidden_desktop(|| {
        let app = App::start("second-start");
        assert!(panel::reveal_running(app.profile.window_class()));
        assert_eq!(window::pump(), None);
        assert_eq!(app.state(), State::Small);
        assert!(window::is_visible(app.panel_window()));
    });
}
