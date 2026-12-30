//! The watch on the window in front, fed by the notices of the service
//! window and looking at a scripted desktop.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use notch::platform::service_window::message;
use notch::smart::front::fake::FakeFront;
use notch::smart::front::{FrontWindow, Watcher, WindowId};

use crate::support::{deliver, on_hidden_desktop, service_window};

fn front(number: isize) -> FrontWindow {
    FrontWindow {
        window: WindowId::from_raw(number),
        process: "sample.exe".to_owned(),
        window_class: "Sample".to_owned(),
    }
}

#[test]
fn the_watcher_looks_on_a_notice_only_and_stops_when_dropped() {
    on_hidden_desktop(|| {
        let window = service_window("front");
        let desktop = FakeFront::new();
        desktop.put(Some(front(1)));
        let reports = Rc::new(RefCell::new(Vec::new()));
        let kept = Rc::clone(&reports);
        let port = Arc::new(desktop.clone());
        let watcher = Watcher::attach(&window, port, move |front| kept.borrow_mut().push(front));
        // Nothing is reported for the state at the start.
        assert!(reports.borrow().is_empty());

        // Two notices for one change are one report, and a moment without
        // a window in front is none.
        deliver(&window, message::FOREGROUND, 0, 0);
        deliver(&window, message::FOREGROUND, 0, 0);
        desktop.put(None);
        deliver(&window, message::FOREGROUND, 0, 0);
        assert_eq!(*reports.borrow(), [front(1)]);

        desktop.put(Some(front(2)));
        deliver(&window, message::FOREGROUND, 0, 0);
        assert_eq!(*reports.borrow(), [front(1), front(2)]);

        drop(watcher);
        desktop.put(Some(front(1)));
        deliver(&window, message::FOREGROUND, 0, 0);
        assert_eq!(reports.borrow().len(), 2);
    });
}
