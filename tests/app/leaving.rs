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
/// Windows brings its power messages with threads of its own, and now and
/// then adds one to them, which stays with its handles. There are only a
/// few, so before long a round comes without a new one.
const ROUNDS: usize = 6;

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

/// Whether a round of lives gives back every handle and window it took.
fn one_round(round: usize) -> bool {
    let before = Usage::now().unwrap();
    for cycle in 0..CYCLES {
        one_life(&format!("life-{round}-{cycle}"));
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
    after.user_objects == before.user_objects
        && after.gdi_objects == before.gdi_objects
        && after.handles <= before.handles
}

#[test]
fn the_app_gives_back_every_handle_and_window_it_took() {
    // The counts are of the whole process: no other test may be at work.
    alone_on_a_hidden_desktop(|| {
        for cycle in 0..WARM_UP {
            one_life(&format!("warm-{cycle}"));
        }
        // What the app leaves behind, it leaves behind in every round.
        assert!((0..ROUNDS).any(one_round));
    });
}
