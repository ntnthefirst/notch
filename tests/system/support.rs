//! What every test of the system parts needs: a hidden desktop to work
//! on, a service window, and a way to hand it messages.

use std::sync::atomic::{AtomicU32, Ordering};

use notch::dev::desktop::{self, IsolatedDesktop};
use notch::platform::service_window::{Message, ServiceWindow};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, SendMessageW,
};

/// Runs `work` on a thread that is attached to a new hidden desktop.
pub fn on_hidden_desktop<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    let isolated = IsolatedDesktop::create().unwrap();
    let name = isolated.name().to_owned();
    isolated
        .run(|| {
            // Nothing in these tests may run anywhere but out of sight.
            assert_eq!(desktop::current_thread_desktop_name().unwrap(), name);
            work()
        })
        .unwrap()
}

/// A window class name that no other test in this process uses.
pub fn unique_class(tag: &str) -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("Notch.SystemTest.{tag}.{}.{number}", std::process::id())
}

/// A service window on the desktop of the calling thread.
pub fn service_window(tag: &str) -> ServiceWindow {
    ServiceWindow::create(&unique_class(tag)).unwrap()
}

/// Handles the messages waiting for this thread.
pub fn pump() {
    let mut message = MSG::default();
    // SAFETY: `message` is valid for writes and reads, and a null window
    // means every window of this thread.
    unsafe {
        while PeekMessageW(&mut message, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&message);
        }
    }
}

/// Queues a message for the window and lets the window handle it.
pub fn deliver(window: &ServiceWindow, message: u32, wparam: usize, lparam: isize) {
    window
        .handle()
        .post(message, Message { wparam, lparam })
        .unwrap();
    pump();
}

/// Hands a message to the window at once, for the messages Windows only
/// lets through that way. It goes to this window alone.
pub fn send(window: &ServiceWindow, message: u32, wparam: usize, lparam: isize) {
    // SAFETY: the window belongs to this thread, so the call runs its
    // window procedure before it returns. The values are plain numbers.
    unsafe {
        SendMessageW(
            window.handle().raw(),
            message,
            WPARAM(wparam),
            LPARAM(lparam),
        )
    };
}
