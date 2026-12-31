use super::*;

const FIRST_REGISTERED: u32 = 0xC000;
const LAST_REGISTERED: u32 = 0xFFFF;

fn recorder() -> (Rc<RefCell<Vec<Message>>>, Handler) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&seen);
    let handler: Handler = Rc::new(RefCell::new(move |values| sink.borrow_mut().push(values)));
    (seen, handler)
}

fn values(wparam: usize) -> Message {
    Message { wparam, lparam: 0 }
}

#[test]
fn a_message_reaches_only_the_handlers_of_that_message() {
    let routes = Routes::default();
    let (first, handler) = recorder();
    routes.add(10, handler);
    let (second, handler) = recorder();
    routes.add(11, handler);

    routes.dispatch(10, values(7));
    assert_eq!(*first.borrow(), [values(7)]);
    assert!(second.borrow().is_empty());
}

#[test]
fn handlers_of_one_message_run_in_the_order_they_were_added() {
    let routes = Routes::default();
    let order = Rc::new(RefCell::new(Vec::new()));
    for name in ["a", "b", "c"] {
        let order = Rc::clone(&order);
        routes.add(
            5,
            Rc::new(RefCell::new(move |_| order.borrow_mut().push(name))),
        );
    }
    routes.dispatch(5, Message::default());
    assert_eq!(*order.borrow(), ["a", "b", "c"]);
}

#[test]
fn a_removed_handler_is_not_called_again() {
    let routes = Routes::default();
    let (seen, handler) = recorder();
    let id = routes.add(5, handler);
    routes.dispatch(5, values(1));
    routes.remove(id);
    routes.dispatch(5, values(2));
    assert_eq!(*seen.borrow(), [values(1)]);
}

#[test]
fn a_handler_at_work_is_not_entered_a_second_time() {
    let routes = Rc::new(Routes::default());
    let calls = Rc::new(Cell::new(0));
    let inner = Rc::clone(&routes);
    let count = Rc::clone(&calls);
    routes.add(
        5,
        Rc::new(RefCell::new(move |_| {
            count.set(count.get() + 1);
            inner.dispatch(5, Message::default());
        })),
    );
    routes.dispatch(5, Message::default());
    assert_eq!(calls.get(), 1);
}

#[test]
fn a_handler_may_end_another_subscription_while_it_runs() {
    let routes = Rc::new(Routes::default());
    let (seen, handler) = recorder();
    let victim = Subscription {
        routes: Rc::downgrade(&routes),
        id: routes.add(6, handler),
    };
    let mut victim = Some(victim);
    routes.add(5, Rc::new(RefCell::new(move |_| drop(victim.take()))));

    routes.dispatch(5, Message::default());
    routes.dispatch(6, values(1));
    assert!(seen.borrow().is_empty());
}

#[test]
fn a_subscription_that_outlives_its_window_ends_quietly() {
    let routes = Rc::new(Routes::default());
    let (_, handler) = recorder();
    let subscription = Subscription {
        routes: Rc::downgrade(&routes),
        id: routes.add(5, handler),
    };
    drop(routes);
    drop(subscription);
}

#[test]
fn the_taskbar_message_has_a_number_windows_registered() {
    let number = taskbar_created().unwrap();
    assert!((FIRST_REGISTERED..=LAST_REGISTERED).contains(&number));
    assert_eq!(taskbar_created().unwrap(), number);
    assert_ne!(registered_message("Notch.UnitTest.Other").unwrap(), number);
}

/// The names a module of the service window declares, read from the
/// source: a number that is added there and not here fails the test.
fn declared_in(module: &str) -> Vec<&'static str> {
    let window = include_str!("../service_window.rs");
    let source = match window.find(&format!("pub mod {module} {{")) {
        Some(start) => &window[start..],
        None => {
            assert_eq!(module, "message");
            include_str!("message.rs")
        }
    };
    source
        .lines()
        .take_while(|line| *line != "}")
        .filter_map(|line| {
            let line = line.trim();
            let own = line.strip_prefix("pub const ");
            let own = own.and_then(|rest| rest.split(':').next());
            let of_windows = line.strip_prefix("pub use ");
            let of_windows = of_windows.and_then(|rest| rest.split(" as ").nth(1));
            own.or(of_windows.map(|name| name.trim_end_matches(';')))
        })
        .collect()
}

fn all_differ<T: Copy + PartialEq + std::fmt::Debug>(module: &str, numbers: &[(&str, T)]) {
    let names: Vec<&str> = numbers.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        declared_in(module),
        names,
        "a number of `{module}` is missing"
    );
    for (index, (name, number)) in numbers.iter().enumerate() {
        for (other, taken) in &numbers[..index] {
            assert_ne!(number, taken, "{name} and {other} share a number");
        }
    }
}

#[test]
fn every_message_has_a_number_of_its_own() {
    all_differ(
        "message",
        &[
            ("CLIPBOARD_CHANGE", message::CLIPBOARD_CHANGE),
            ("CLOSE", message::CLOSE),
            ("DISPLAY_CHANGE", message::DISPLAY_CHANGE),
            ("END_SESSION", message::END_SESSION),
            ("HOTKEY", message::HOTKEY),
            ("POWER", message::POWER),
            ("SETTING_CHANGE", message::SETTING_CHANGE),
            ("TIME_CHANGE", message::TIME_CHANGE),
            ("TIMER", message::TIMER),
            ("SESSION_CHANGE", message::SESSION_CHANGE),
            ("TRAY", message::TRAY),
            ("APP_BAR", message::APP_BAR),
            ("FOREGROUND", message::FOREGROUND),
            ("REQUESTS", message::REQUESTS),
            ("PARTS", message::PARTS),
        ],
    );
}

#[test]
fn every_timer_has_a_number_of_its_own() {
    all_differ(
        "timer",
        &[
            ("TRAY_RETRY", timer::TRAY_RETRY),
            ("CLIPBOARD_RETRY", timer::CLIPBOARD_RETRY),
            ("HANDOVER", timer::HANDOVER),
            ("PARTS", timer::PARTS),
        ],
    );
}

#[test]
fn the_service_class_is_derived_from_the_panel_class() {
    assert_eq!(
        ServiceWindow::class_for("Notch.Shell"),
        "Notch.Shell.Service"
    );
}
