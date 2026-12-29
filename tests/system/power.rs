//! Power notices: once asked, Windows sends them to the service window.

use std::cell::Cell;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use notch::platform::power::{self, Subscription};
use notch::platform::service_window::message;

use crate::support::{on_hidden_desktop, pump, service_window};

/// Windows sends the current value of every watched setting right after
/// it was asked. This is ample time for the first of them.
const PATIENCE: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(10);

#[test]
fn the_service_window_is_told_the_power_state_without_asking() {
    let seen = on_hidden_desktop(|| {
        let window = service_window("power");
        let changes = Rc::new(Cell::new(0_u32));
        let counted = Rc::clone(&changes);
        let _notices = window.subscribe(message::POWER, move |values| {
            if power::is_change(values.wparam) {
                counted.set(counted.get() + 1);
            }
        });
        let subscription = Subscription::register(window.handle().raw()).unwrap();
        let deadline = Instant::now() + PATIENCE;
        while changes.get() == 0 && Instant::now() < deadline {
            pump();
            thread::sleep(PAUSE);
        }
        drop(subscription);
        changes.get()
    });
    assert!(seen > 0, "no power notice arrived within {PATIENCE:?}");
}
