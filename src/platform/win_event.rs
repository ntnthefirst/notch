//! Lets Windows tell this process when another window comes to the front.
//!
//! The hook runs in this process: Windows queues the event and calls back
//! on the thread that asked, while that thread handles its messages.
//! Nothing is loaded into other programs.

use std::cell::Cell;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, HMODULE, HWND, LPARAM, WPARAM};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, PostMessageW, WINEVENT_OUTOFCONTEXT,
};
use windows::core::{Error, Result};

/// The events after which another window can be in front. A minimised
/// window that is brought back does not always announce itself as a
/// change of the window in front, so its own event is watched too.
const WATCHED: [u32; 2] = [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND];

thread_local! {
    /// Where the hook of this thread reports to: a window and the message
    /// to post to it.
    static TARGET: Cell<Option<(isize, u32)>> = const { Cell::new(None) };
}

/// Posts a message to a window each time another window comes to the
/// front, until it is dropped. A thread has one at most, and has to
/// handle its messages for the reports to arrive.
pub struct ForegroundHook(Vec<HWINEVENTHOOK>);

impl ForegroundHook {
    /// Starts reporting to `window`, a window of the calling thread, with
    /// `message`.
    pub fn install(window: HWND, message: u32) -> Result<Self> {
        if TARGET.get().is_some() {
            return Err(Error::from(ERROR_ALREADY_EXISTS));
        }
        let mut hooks = Self(Vec::with_capacity(WATCHED.len()));
        for event in WATCHED {
            // SAFETY: without a module and with this flag the callback
            // runs in this process, on this thread. The callback is a
            // function of this binary and stays valid.
            let hook = unsafe {
                SetWinEventHook(
                    event,
                    event,
                    HMODULE::default(),
                    Some(on_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            if hook.is_invalid() {
                // Leaving drops `hooks`, which removes what was set.
                return Err(Error::from_win32());
            }
            hooks.0.push(hook);
        }
        TARGET.set(Some((window.0 as isize, message)));
        Ok(hooks)
    }
}

impl Drop for ForegroundHook {
    fn drop(&mut self) {
        TARGET.set(None);
        for hook in self.0.drain(..) {
            // SAFETY: the hook was set by this value, on this thread, and
            // is removed only here.
            let _ = unsafe { UnhookWinEvent(hook) };
        }
    }
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    relay(event);
}

/// Passes an event on to the window that asked. The work is left to the
/// handler of the message, so Windows gets its answer at once.
fn relay(event: u32) {
    if !WATCHED.contains(&event) {
        return;
    }
    if let Some((window, message)) = TARGET.get() {
        let window = HWND(window as *mut _);
        // SAFETY: the call takes plain values; a window that is gone
        // makes it fail, which loses nothing.
        let _ = unsafe { PostMessageW(window, message, WPARAM(0), LPARAM(0)) };
    }
}

// The hook is set on a hidden desktop, where no window of the user is.
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, WM_APP,
    };

    use super::*;
    use crate::dev::desktop::IsolatedDesktop;
    use crate::platform::service_window::ServiceWindow;

    const REPORT: u32 = WM_APP + 77;

    /// Runs `work` on a hidden desktop with a window that counts the
    /// reports it gets.
    fn with_counting_window(tag: &str, work: impl FnOnce(&ServiceWindow, &dyn Fn() -> u32) + Send) {
        let class = format!("Notch.WinEventTest.{tag}.{}", std::process::id());
        IsolatedDesktop::create()
            .unwrap()
            .run(|| {
                let window = ServiceWindow::create(&class).unwrap();
                let count = Rc::new(Cell::new(0_u32));
                let seen = Rc::clone(&count);
                let _reports = window.subscribe(REPORT, move |_| seen.set(seen.get() + 1));
                let handled = || {
                    let mut message = MSG::default();
                    // SAFETY: `message` is valid for writes and reads, and
                    // a null window means every window of this thread.
                    unsafe {
                        while PeekMessageW(&mut message, HWND::default(), 0, 0, PM_REMOVE).as_bool()
                        {
                            DispatchMessageW(&message);
                        }
                    }
                    count.get()
                };
                work(&window, &handled);
            })
            .unwrap();
    }

    #[test]
    fn a_window_coming_forward_is_reported_to_the_window_that_asked() {
        with_counting_window("report", |window, handled| {
            let hook = ForegroundHook::install(window.handle().raw(), REPORT).unwrap();
            relay(EVENT_SYSTEM_FOREGROUND);
            relay(EVENT_SYSTEM_MINIMIZEEND);
            assert_eq!(handled(), 2);

            // Other events are not passed on.
            relay(EVENT_SYSTEM_FOREGROUND + 1);
            assert_eq!(handled(), 2);

            drop(hook);
            relay(EVENT_SYSTEM_FOREGROUND);
            relay(EVENT_SYSTEM_MINIMIZEEND);
            assert_eq!(handled(), 2);
        });
    }

    #[test]
    fn a_thread_has_one_hook_at_most_and_can_set_one_again_later() {
        with_counting_window("single", |window, _| {
            let target = window.handle().raw();
            let first = ForegroundHook::install(target, REPORT).unwrap();
            assert!(ForegroundHook::install(target, REPORT).is_err());
            drop(first);
            assert!(ForegroundHook::install(target, REPORT).is_ok());
        });
    }
}
