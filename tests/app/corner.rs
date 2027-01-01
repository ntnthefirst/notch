//! The two buttons in the corner of the open panel, from the click to
//! what comes of it: the window with the settings, and the notch that
//! stays.

use notch::app::parts::settings::shown;
use notch::platform::message::{Message, PointerEvent};
use notch::platform::px::PxPoint;
use notch::platform::window;
use notch::reveal::State;
use notch::settings::general::Mode;
use notch::settings::pages::Page;
use notch::settings::store;
use notch::storage::DataDir;
use notch::ui::{Id, Value};

use crate::settings::close;
use crate::support::{App, FAR_AWAY, SETTLE_MS, on_a_hidden_desktop};

const SETTINGS: Id = Id::new("corner").child("settings");
const PIN: Id = Id::new("corner").child("pin");

impl App {
    fn is_pinned(&self) -> bool {
        self.look(|host, _| {
            let pin = host.kit().frame().get(PIN).map(|pin| pin.value);
            pin == Some(Value::Toggle(true))
        })
    }

    fn stored_mode(&self) -> Mode {
        let data = DataDir::new(self.profile.data_dir());
        store::load(&data).value.settings().general.mode
    }

    /// The pointer leaves, and everything gets the time to go.
    fn walk_away(&self) {
        self.point_at(FAR_AWAY);
        self.pass(5_000);
    }
}

#[test]
fn the_pin_keeps_the_notch_and_lets_it_go_again() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("pin");
        app.open(Page::Home);
        assert!(!app.is_pinned());
        app.click(PIN);
        app.pass(SETTLE_MS);
        // The panel stays as it is, and the choice is kept.
        assert_eq!(app.state(), State::Open);
        assert!(app.is_pinned());
        assert_eq!(app.stored_mode(), Mode::AlwaysVisible);
        app.walk_away();
        assert_eq!(app.state(), State::Small);
        assert!(window::is_visible(app.panel_window()));

        app.open(Page::Home);
        app.click(PIN);
        app.pass(SETTLE_MS);
        assert_eq!(app.state(), State::Open);
        assert!(!app.is_pinned());
        assert_eq!(app.stored_mode(), Mode::AutoHide);
        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn a_pinned_notch_still_makes_way_for_full_screen() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("pin-full-screen");
        app.open(Page::Home);
        app.click(PIN);
        app.walk_away();
        assert_eq!(app.state(), State::Small);
        app.running.panel().full_screen(true);
        app.pass(SETTLE_MS);
        assert_eq!(app.state(), State::Suppressed);
        assert!(!window::is_visible(app.panel_window()));
        app.running.panel().full_screen(false);
        app.pass(SETTLE_MS);
        assert_eq!(app.state(), State::Small);
    });
}

#[test]
fn the_settings_come_and_the_panel_goes() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("corner-settings");
        app.open(Page::Home);
        assert!(shown().is_none());
        app.click(SETTINGS);
        let settings = shown().unwrap();
        assert!(settings.is_open());
        assert_ne!(app.state(), State::Open);
        app.leave();
        let id = settings.id();
        drop(settings);
        close(&app, id);
        app.assert_asleep();
    });
}

#[test]
fn the_bubble_draws_while_it_moves_and_not_after() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("bubble");
        app.open(Page::Tray);
        // While the page waits for its files, its spinner draws.
        app.settle();
        let tab = Id::new("page-switcher").child(Page::Home.code());
        let at = app.look(|host, _| host.kit().frame().get(tab).unwrap().rect.center());
        let at = PxPoint::new(at.x as i32, at.y as i32);
        app.pass(SETTLE_MS);
        let before = app.frames();
        window::send(
            app.panel_window(),
            Message::Pointer(PointerEvent::Moved, at),
        );
        app.pass(300);
        assert!(app.frames() > before + 5, "it did not flow");
        // The tooltip comes as well, and then nothing moves any more.
        app.pass(SETTLE_MS);
        let rested = app.frames();
        app.pass(2_000);
        assert_eq!(app.frames(), rested);
        assert_eq!(app.page(), Some(Page::Tray));
    });
}
