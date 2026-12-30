//! What goes wrong or changes while the pages are at work.

use std::time::{Duration, Instant};

use notch::platform::display::Monitor;
use notch::platform::message::{Button, Message, PointerEvent};
use notch::platform::px::PxPoint;
use notch::platform::service_window::message;
use notch::platform::window;
use notch::reveal::State;
use notch::settings::pages::Page;

use crate::pages::song;
use crate::support::{App, FULL_HD, SETTLE_MS, alone_on_a_hidden_desktop, on_a_hidden_desktop};

#[test]
fn the_panel_can_go_while_a_page_is_at_work() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("at-work");
        app.until(|app| app.fakes().players.is_watched());
        app.fakes().players.tell(song());
        // Halfway the way open, and with the button down.
        app.running.panel().open_page(Page::Media);
        app.pass(100);
        app.put_away();
        app.assert_asleep();
        app.open(Page::Calendar);
        let at = PxPoint::new(300, 100);
        let press = PointerEvent::Pressed(Button::Primary);
        window::send(app.panel_window(), Message::Pointer(press, at));
        app.put_away();
        app.assert_asleep();
        assert!(!app.look(|host, _| host.is_held()));
        // What it left behind does not get in the way of the next time.
        app.open(Page::Home);
        assert_eq!(app.page(), Some(Page::Home));
    });
}

#[test]
fn the_app_ends_at_once_while_its_workers_are_busy() {
    alone_on_a_hidden_desktop(|| {
        let app = App::with_pages("busy");
        app.until(|app| app.fakes().players.is_watched());
        app.fakes().players.tell(song());
        // The calendars are being read and nothing of it was picked up.
        app.running.panel().open_page(Page::Calendar);
        app.pass(50);
        let start = Instant::now();
        window::ask_to_close(app.panel_window()).unwrap();
        assert_eq!(window::pump(), Some(0));
        let players = app.fakes().players.clone();
        drop(app);
        assert!(start.elapsed() < Duration::from_secs(5));
        assert!(!players.is_watched());
    });
}

#[test]
fn when_windows_ends_everything_is_written_before_it_is_answered() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("session");
        app.until(|app| app.fakes().players.is_watched());
        // Another program refused, so the session goes on.
        app.deliver(message::END_SESSION, 0, 0);
        assert!(app.fakes().players.is_watched());
        app.deliver(message::END_SESSION, 1, 0);
        assert!(!app.fakes().players.is_watched());
        // The window is still there for a moment, and does no harm.
        app.running.panel().open_page(Page::Home);
        app.pass(SETTLE_MS);
        assert_eq!(app.stage().look_at(|_, _| ()), None);
    });
}

#[test]
fn a_device_that_went_away_is_made_again() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("lost");
        app.open(Page::Home);
        let frames = app.frames();
        app.broken.set(true);
        app.running.panel().remote().redraw();
        app.pass(1_000);
        assert_eq!(app.frames(), frames);
        app.broken.set(false);
        app.pass(5_000);
        assert!(app.frames() > frames);
        assert_eq!(app.state(), State::Open);
        app.put_away();
        app.assert_asleep();
    });
}

#[test]
fn another_scaling_draws_the_same_page_larger() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("scaling");
        app.until(|app| app.fakes().players.is_watched());
        app.fakes().players.tell(song());
        app.open(Page::Media);
        let place = |app: &App| {
            app.look(|host, cx| {
                let title = host.kit().frame().elements().len();
                (title, cx.env.scale)
            })
        };
        let (elements, scale) = place(&app);
        assert_eq!(scale, 1.0);
        app.desk.monitor.set(Some(Monitor {
            bounds: FULL_HD,
            work: FULL_HD,
            dpi: 192,
        }));
        window::send(app.panel_window(), Message::SurroundingsChanged);
        app.pass(SETTLE_MS);
        assert_eq!(place(&app), (elements, 2.0));
        assert_eq!(app.page(), Some(Page::Media));
    });
}
