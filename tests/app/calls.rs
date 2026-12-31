//! The call, the microphone and the mirror, from what Windows records to
//! the fakes.

use notch::calls::OpenWindow;
use notch::calls::{AppRef, Device, Usage, WindowId};
use notch::pages::calls::{CALL_VIEW, MIRROR_BUTTON};
use notch::settings::pages::Page;
use notch::ui::Id;

use crate::support::{App, NINE, on_a_hidden_desktop};

const CALLS: Id = Id::new("calls");
const WINDOW: WindowId = WindowId(42);

/// Teams has had the microphone for a minute.
fn a_call(app: &App) {
    let calls = &app.fakes().calls;
    calls.put_windows(vec![OpenWindow {
        id: WINDOW,
        process: "ms-teams.exe".to_owned(),
        title: "Meeting | Microsoft Teams".to_owned(),
        class: "TeamsWebView".to_owned(),
    }]);
    calls.put_usage(Ok(vec![Usage {
        device: Device::Microphone,
        app: AppRef::Packaged("MSTeams_8wekyb3d8bbwe".to_owned()),
        started_unix_ms: NINE - 60_000,
        stopped_unix_ms: 0,
    }]));
}

#[test]
fn a_call_shows_without_the_panel_and_its_buttons_reach_the_ports() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("calls-call");
        let (calls, sound) = (app.fakes().calls.clone(), app.fakes().sound.clone());
        sound.put_microphone(Some(false));
        assert!(calls.is_watched());

        a_call(&app);
        app.until(|app| app.look(|_, cx| cx.models.call.is_some()));

        app.open(Page::Calls);
        assert!(app.shows(CALLS.child("return")));
        app.click(CALLS.child("mute"));
        app.pass(200);
        assert_eq!(
            app.look(|_, cx| cx.models.calls.microphone),
            Some(true),
            "the press muted"
        );
        app.click(CALLS.child("return"));
        assert_eq!(calls.raised(), [WINDOW]);

        calls.refuse(true);
        app.pass(200);
        app.click(CALLS.child("return"));
        app.pass(200);
        assert!(app.shows(CALLS.child("trouble")));

        app.leave();
        app.assert_asleep();
    });
}

#[test]
fn the_camera_waits_for_a_press_and_stops_with_the_panel() {
    on_a_hidden_desktop(|| {
        let app = App::with_pages("calls-mirror");
        let camera = app.fakes().camera.clone();
        a_call(&app);
        app.open(Page::Calls);
        assert!(!camera.is_on());
        assert!(app.shows(CALL_VIEW) || app.shows(CALLS.child("app")));

        app.click(MIRROR_BUTTON);
        app.pass(200);
        assert!(camera.is_on());

        app.leave();
        assert!(!camera.is_on());
        assert_eq!(camera.opened(), 1);
        app.assert_asleep();
    });
}
