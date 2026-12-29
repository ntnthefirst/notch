//! The watch on the window in front, fed by the notices of the service
//! window. Which window is in front for a hidden desktop, if any, is up
//! to Windows, so these tests count calls and never look at a window.

use std::cell::Cell;
use std::rc::Rc;

use notch::platform::foreground::Watcher;
use notch::platform::service_window::message;

use crate::support::{deliver, on_hidden_desktop, service_window};

#[test]
fn the_watcher_looks_on_a_notice_only_and_stops_when_dropped() {
    on_hidden_desktop(|| {
        let window = service_window("front");
        let reports = Rc::new(Cell::new(0_u32));
        let counted = Rc::clone(&reports);
        let watcher = Watcher::attach(&window, move |_| counted.set(counted.get() + 1));
        // Nothing is reported for the state at the start.
        assert_eq!(reports.get(), 0);

        deliver(&window, message::FOREGROUND, 0, 0);
        deliver(&window, message::FOREGROUND, 0, 0);
        let seen = reports.get();
        // At most one report per notice.
        assert!(seen <= 2);

        drop(watcher);
        deliver(&window, message::FOREGROUND, 0, 0);
        assert_eq!(reports.get(), seen);
    });
}
