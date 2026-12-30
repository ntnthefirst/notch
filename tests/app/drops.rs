//! Files dragged to the edge from another program: the panel comes out
//! for them and hands what is dropped to whoever takes it. The steps of
//! the drag are made up; a real one needs a mouse.

use std::path::PathBuf;

use notch::geometry::Point;
use notch::platform::dragdrop::{DropEvent, DropRegistration, Ole, ScreenPoint};
use notch::platform::px::PxPoint;
use notch::platform::window::{self, WindowId};
use notch::reveal::State;
use notch::shelf::payload::{Feedback, Offer, Payload};
use notch::theme::reveal::{DRAG_DWELL_MS, DRAG_REST_MS};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::WindowFromPoint;

use crate::support::{App, FAR_AWAY, ON_EDGE, SETTLE_MS, on_a_hidden_desktop};

const AT_EDGE: ScreenPoint = ScreenPoint { x: 960, y: 0 };
const ON_PANEL: ScreenPoint = ScreenPoint { x: 700, y: 150 };

fn files() -> Vec<PathBuf> {
    vec![PathBuf::from(r"C:\made-up\report.pdf")]
}

/// Whether Windows finds the panel at this pixel, as it does for a drag.
fn windows_finds_it_at(panel: WindowId, at: PxPoint) -> bool {
    // SAFETY: the call takes a plain point.
    unsafe { WindowFromPoint(POINT { x: at.x, y: at.y }) == panel.hwnd() }
}

impl App {
    fn drag(&self, event: DropEvent) -> Feedback {
        self.running.panel().dragged(event)
    }
}

#[test]
fn what_is_carried_to_the_edge_finds_the_window_there() {
    on_a_hidden_desktop(|| {
        let app = App::start("carry");
        let panel = app.panel_window();
        app.point_at(ON_EDGE);
        assert!(!window::is_visible(panel));

        app.point_at(FAR_AWAY);
        app.desk.primary_down.set(true);
        app.point_at(FAR_AWAY);
        app.point_at(ON_EDGE);
        assert_eq!(app.state(), State::Hidden);
        assert!(window::is_visible(panel));
        assert!(windows_finds_it_at(panel, ON_EDGE));
        // Only the strip along the edge: right below it a click passes.
        assert!(!windows_finds_it_at(panel, PxPoint::new(960, 4)));

        app.desk.primary_down.set(false);
        app.point_at(ON_EDGE);
        assert!(!window::is_visible(panel));
    });
}

#[test]
fn a_file_at_the_edge_brings_the_panel_out_and_a_drop_reaches_its_taker() {
    on_a_hidden_desktop(|| {
        let app = App::start("drop");
        app.desk.primary_down.set(true);
        app.point_at(FAR_AWAY);
        app.point_at(ON_EDGE);
        let offer = Offer::Files(files());
        let entered = app.drag(DropEvent::Enter {
            offer: offer.clone(),
            at: AT_EDGE,
        });
        assert_eq!(entered, Feedback::Copy);
        app.pass(u64::from(DRAG_DWELL_MS) + 20);
        assert_eq!(app.state(), State::Small);
        app.pass(u64::from(DRAG_REST_MS) + 20);
        assert_eq!(app.state(), State::Open);
        app.pass(SETTLE_MS);

        app.desk
            .cursor
            .set(Some(PxPoint::new(ON_PANEL.x, ON_PANEL.y)));
        assert_eq!(app.drag(DropEvent::Over { at: ON_PANEL }), Feedback::Copy);
        let dropped = app.drag(DropEvent::Drop {
            payload: Payload::Files(files()),
            at: ON_PANEL,
        });
        assert_eq!(dropped, Feedback::Copy);
        // The window starts at pixel 560; a point is the middle of a pixel.
        let on_panel = Point::new(140.5, 150.5);
        assert_eq!(
            *app.taken.drops.borrow(),
            [(Payload::Files(files()), on_panel)]
        );
        let hovers = app.taken.hovers.borrow();
        assert_eq!(
            hovers.first(),
            Some(&(offer.clone(), Point::new(400.5, 0.5)))
        );
        assert_eq!(hovers.last(), Some(&(offer, on_panel)));
        assert_eq!(app.state(), State::Open);
    });
}

#[test]
fn a_drag_that_goes_elsewhere_lets_the_panel_go_back() {
    on_a_hidden_desktop(|| {
        let app = App::start("leave");
        app.desk.primary_down.set(true);
        app.point_at(FAR_AWAY);
        app.point_at(ON_EDGE);
        app.drag(DropEvent::Enter {
            offer: Offer::Text,
            at: AT_EDGE,
        });
        app.desk.cursor.set(Some(FAR_AWAY));
        assert_eq!(app.drag(DropEvent::Leave), Feedback::None);
        assert_eq!(*app.taken.left.borrow(), 1);
        app.desk.primary_down.set(false);
        app.point_at(FAR_AWAY);
        app.pass(SETTLE_MS);
        assert_eq!(app.state(), State::Hidden);
        assert!(!window::is_visible(app.panel_window()));
        assert_eq!(*app.taken.drops.borrow(), []);
    });
}

#[test]
fn the_window_takes_drags_until_it_closes() {
    on_a_hidden_desktop(|| {
        let app = App::start("registered");
        let panel = app.panel_window();
        // A window takes one registration, and the app holds it.
        let ole = Ole::initialise().unwrap();
        let second = DropRegistration::register(panel.hwnd(), Box::new(|_| Feedback::None), &ole);
        assert!(second.is_err());
        window::ask_to_close(panel).unwrap();
        assert_eq!(window::pump(), Some(0));
        assert_eq!(window::find(app.profile.window_class()), None);
    });
}
