//! The service window: hidden, top-level, and passing each message to the
//! handlers that asked for it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use notch::dev::desktop;
use notch::platform::service_window::{Message, ServiceWindow, taskbar_created, timer};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsWindow, IsWindowVisible, SendMessageW, WM_APP, WM_CLOSE, WM_TIMER,
};
use windows::core::{HSTRING, PCWSTR};

use crate::support::{deliver, on_hidden_desktop, pump, service_window, unique_class};

const WM_SAMPLE: u32 = WM_APP + 100;
const WM_OTHER: u32 = WM_APP + 101;

/// Longest wait for something Windows does in its own time.
const PATIENCE: Duration = Duration::from_secs(5);

/// Whether the calling thread can find a top-level window of this class,
/// which it only can on its own desktop.
fn sees_window(class_name: &str) -> bool {
    let class = HSTRING::from(class_name);
    // SAFETY: the class name is a null-terminated string that outlives the
    // call, and a null title matches every window.
    unsafe { FindWindowW(&class, PCWSTR::null()) }.is_ok()
}

fn recorder(window: &ServiceWindow, message: u32) -> Rc<RefCell<Vec<Message>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&seen);
    // Leaked on purpose: the subscription lasts as long as the window.
    std::mem::forget(window.subscribe(message, move |values| sink.borrow_mut().push(values)));
    seen
}

#[test]
fn a_posted_message_reaches_its_handler_with_both_values() {
    on_hidden_desktop(|| {
        let window = service_window("values");
        let seen = recorder(&window, WM_SAMPLE);
        let other = recorder(&window, WM_OTHER);

        deliver(&window, WM_SAMPLE, 40, -2);

        let expected = Message {
            wparam: 40,
            lparam: -2,
        };
        assert_eq!(*seen.borrow(), [expected]);
        assert!(other.borrow().is_empty());
    });
}

#[test]
fn the_window_is_top_level_hidden_and_only_on_its_own_desktop() {
    on_hidden_desktop(|| {
        let class = unique_class("hidden");
        let window = ServiceWindow::create(&class).unwrap();
        // SAFETY: the window is alive until `window` is dropped.
        assert!(!unsafe { IsWindowVisible(window.handle().raw()) }.as_bool());
        // Found by class, which a message-only window would not be: only
        // a top-level window gets the broadcasts of Explorer.
        assert!(sees_window(&class));

        let class_for_outsider = class.clone();
        let outsider_sees_it = thread::spawn(move || {
            let outside = desktop::current_thread_desktop_name().unwrap();
            assert!(!desktop::is_harness_name(&outside));
            sees_window(&class_for_outsider)
        })
        .join()
        .unwrap();
        assert!(!outsider_sees_it);

        drop(window);
        assert!(!sees_window(&class));
    });
}

#[test]
fn a_dropped_subscription_gets_no_more_messages() {
    on_hidden_desktop(|| {
        let window = service_window("unsubscribe");
        let count = Rc::new(Cell::new(0));
        let counter = Rc::clone(&count);
        let subscription = window.subscribe(WM_SAMPLE, move |_| counter.set(counter.get() + 1));

        deliver(&window, WM_SAMPLE, 0, 0);
        drop(subscription);
        deliver(&window, WM_SAMPLE, 0, 0);

        assert_eq!(count.get(), 1);
    });
}

#[test]
fn a_request_to_close_is_passed_on_and_leaves_the_window_alive() {
    on_hidden_desktop(|| {
        let window = service_window("close");
        let asked = recorder(&window, WM_CLOSE);

        deliver(&window, WM_CLOSE, 0, 0);

        assert_eq!(asked.borrow().len(), 1);
        // SAFETY: the call only looks the handle up.
        assert!(unsafe { IsWindow(window.handle().raw()) }.as_bool());
        // And it still works.
        let seen = recorder(&window, WM_SAMPLE);
        deliver(&window, WM_SAMPLE, 1, 1);
        assert_eq!(seen.borrow().len(), 1);
    });
}

#[test]
fn a_handler_is_not_entered_again_by_a_message_it_sends_itself() {
    on_hidden_desktop(|| {
        let window = service_window("reentry");
        let raw = window.handle().raw();
        let entered = Rc::new(Cell::new(0));
        let counter = Rc::clone(&entered);
        let _subscription = window.subscribe(WM_SAMPLE, move |_| {
            counter.set(counter.get() + 1);
            // Arrives at once, on this thread, inside this handler: what
            // an open menu does to the handler that opened it.
            // SAFETY: the window is alive and belongs to this thread.
            unsafe { SendMessageW(raw, WM_SAMPLE, WPARAM(0), LPARAM(0)) };
        });

        deliver(&window, WM_SAMPLE, 0, 0);

        assert_eq!(entered.get(), 1);
    });
}

#[test]
fn one_class_cannot_be_used_twice_at_once_and_is_free_again_afterwards() {
    on_hidden_desktop(|| {
        let class = unique_class("twice");
        let first = ServiceWindow::create(&class).unwrap();
        assert!(ServiceWindow::create(&class).is_err());
        // The failed attempt took nothing away from the first window.
        let seen = recorder(&first, WM_SAMPLE);
        deliver(&first, WM_SAMPLE, 3, 0);
        assert_eq!(seen.borrow().len(), 1);

        drop(first);
        assert!(ServiceWindow::create(&class).is_ok());
    });
}

#[test]
fn the_taskbar_broadcast_can_be_subscribed_to_like_any_message() {
    on_hidden_desktop(|| {
        let window = service_window("taskbar");
        let message = taskbar_created().unwrap();
        let seen = recorder(&window, message);

        // Sent to this window only. A real broadcast would reach every
        // program of the user.
        deliver(&window, message, 0, 0);

        assert_eq!(seen.borrow().len(), 1);
    });
}

#[test]
fn a_timer_arrives_as_a_message_until_it_is_stopped() {
    on_hidden_desktop(|| {
        let window = service_window("timer");
        let ticks = recorder(&window, WM_TIMER);
        window.handle().start_timer(timer::TRAY_RETRY, 1).unwrap();

        let started = Instant::now();
        while ticks.borrow().is_empty() && started.elapsed() < PATIENCE {
            thread::sleep(Duration::from_millis(2));
            pump();
        }
        assert_eq!(
            ticks.borrow().first().map(|tick| tick.wparam),
            Some(timer::TRAY_RETRY)
        );

        window.handle().stop_timer(timer::TRAY_RETRY);
        pump();
        let before = ticks.borrow().len();
        thread::sleep(Duration::from_millis(30));
        pump();
        assert_eq!(ticks.borrow().len(), before);
    });
}
