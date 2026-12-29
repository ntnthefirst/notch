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

#[test]
fn the_app_messages_differ_from_each_other() {
    let all = [message::TRAY, message::APP_BAR, message::FOREGROUND];
    for (index, one) in all.iter().enumerate() {
        assert!(!all[..index].contains(one));
    }
}

#[test]
fn the_service_class_is_derived_from_the_panel_class() {
    assert_eq!(
        ServiceWindow::class_for("Notch.Shell"),
        "Notch.Shell.Service"
    );
}
