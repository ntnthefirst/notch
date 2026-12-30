//! Starting and stopping the app leaves nothing behind in the process.

use notch::dev::usage::Usage;
use notch::hotkeys::Action;
use notch::ipc::Request;
use notch::platform::service_window::message;
use notch::platform::window;
use notch::reveal::State;

use crate::requests::tool;
use crate::support::{App, SETTLE_MS, alone_on_a_hidden_desktop};

/// Runs before the first reading: what Windows and its libraries set up
/// once for the process is there by then.
const WARM_UP: usize = 3;
const CYCLES: usize = 15;

/// The app from start to end, with every part used once.
fn one_life(name: &str) {
    let app = App::start(name);
    app.deliver(message::HOTKEY, Action::Toggle.id() as usize, 0);
    app.pass(SETTLE_MS);
    assert_eq!(app.state(), State::Small);
    let listed = app.call(Request::ListWidgets { client: tool() });
    assert!(listed.is_ok());
    window::ask_to_close(app.panel_window()).unwrap();
    assert_eq!(window::pump(), Some(0));
}

#[test]
fn the_app_gives_back_every_handle_and_window_it_took() {
    // The counts are of the whole process: no other test may be at work.
    alone_on_a_hidden_desktop(|| {
        for cycle in 0..WARM_UP {
            one_life(&format!("warm-{cycle}"));
        }
        let before = Usage::now().unwrap();
        for cycle in 0..CYCLES {
            one_life(&format!("life-{cycle}"));
        }
        let after = Usage::now().unwrap();
        println!(
            "handles {} -> {}, drawing objects {} -> {}, desktop objects {} -> {}",
            before.handles,
            after.handles,
            before.gdi_objects,
            after.gdi_objects,
            before.user_objects,
            after.user_objects
        );
        assert_eq!(after.user_objects, before.user_objects);
        assert_eq!(after.gdi_objects, before.gdi_objects);
        assert!(after.handles <= before.handles);
    });
}
