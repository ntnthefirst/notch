//! The isolated desktop: threads attach to it, and windows live on it out
//! of sight and out of reach of the desktop the user works on.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::thread;

use notch::dev::desktop::{self, IsolatedDesktop};
use notch::platform::windows_list;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, HMENU,
    IsWindowVisible, MSG, PM_REMOVE, PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassW,
    SW_SHOWNOACTIVATE, SendMessageW, ShowWindow, UnregisterClassW, WM_APP, WM_QUIT, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR};

/// Answered with the sum of its two parameters.
const WM_PROBE_ADD: u32 = WM_APP + 1;
/// Ends the message loop, with its first parameter as the exit code.
const WM_PROBE_QUIT: u32 = WM_APP + 2;

unsafe extern "system" fn probe_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PROBE_ADD => LRESULT(wparam.0 as isize + lparam.0),
        WM_PROBE_QUIT => {
            // SAFETY: the call has no preconditions.
            unsafe { PostQuitMessage(wparam.0 as i32) };
            LRESULT(0)
        }
        // SAFETY: the arguments are passed on exactly as Windows gave them.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// A window that is never shown, on the desktop of the thread that makes
/// it. Dropping it removes the window and its class.
struct Probe {
    class: HSTRING,
    module: HINSTANCE,
    window: HWND,
}

impl Probe {
    fn create(class_name: &str) -> Self {
        let class = HSTRING::from(class_name);
        // SAFETY: with no name the call returns the module of this
        // process, which stays loaded.
        let module: HINSTANCE = unsafe { GetModuleHandleW(PCWSTR::null()) }.unwrap().into();
        let description = WNDCLASSW {
            lpfnWndProc: Some(probe_proc),
            hInstance: module,
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        // SAFETY: the description and the class name it points to outlive
        // the call, and the window procedure is a function of this binary.
        let atom = unsafe { RegisterClassW(&description) };
        assert_ne!(atom, 0, "the window class could not be registered");
        // SAFETY: the class was registered just above. The window has no
        // parent and no menu, and is not created visible.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                &class,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                HWND::default(),
                HMENU::default(),
                module,
                None,
            )
        }
        .unwrap();
        Self {
            class,
            module,
            window,
        }
    }

    fn is_visible(&self) -> bool {
        // SAFETY: the window is alive until this value is dropped.
        unsafe { IsWindowVisible(self.window) }.as_bool()
    }

    /// Asks the window for the sum of two numbers and waits for the answer.
    fn add(&self, a: usize, b: isize) -> isize {
        // SAFETY: the window is alive and belongs to the calling thread.
        unsafe { SendMessageW(self.window, WM_PROBE_ADD, WPARAM(a), LPARAM(b)) }.0
    }

    /// Queues the message that asks the window to end the message loop.
    fn post_quit(&self, code: usize) {
        // SAFETY: the window is alive and belongs to the calling thread.
        unsafe { PostMessageW(self.window, WM_PROBE_QUIT, WPARAM(code), LPARAM(0)) }.unwrap();
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        // SAFETY: the window and its class were created by this value, on
        // this thread, and are not used after this.
        unsafe {
            let _ = DestroyWindow(self.window);
            let _ = UnregisterClassW(&self.class, self.module);
        }
    }
}

/// Handles the messages waiting for this thread. Returns the exit code if
/// one of them ended the loop.
fn pump_messages() -> Option<usize> {
    let mut message = MSG::default();
    // SAFETY: `message` is valid for writes and reads, and a null window
    // means every window of this thread.
    unsafe {
        while PeekMessageW(&mut message, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
            if message.message == WM_QUIT {
                return Some(message.wParam.0);
            }
            DispatchMessageW(&message);
        }
    }
    None
}

/// Whether the calling thread can find a window of this class, which it
/// only can on its own desktop.
fn sees_window(class_name: &str) -> bool {
    let class = HSTRING::from(class_name);
    // SAFETY: the class name is a null-terminated string that outlives the
    // call, and a null title matches every window.
    unsafe { FindWindowW(&class, PCWSTR::null()) }.is_ok()
}

fn unique_class(tag: &str) -> String {
    format!("Notch.HarnessProbe.{tag}.{}", std::process::id())
}

#[test]
fn the_test_itself_does_not_run_on_a_harness_desktop() {
    let name = desktop::current_thread_desktop_name().unwrap();
    assert!(!name.is_empty());
    assert!(!desktop::is_harness_name(&name));
}

#[test]
fn a_thread_run_on_the_desktop_is_attached_to_it() {
    let isolated = IsolatedDesktop::create().unwrap();
    assert!(desktop::is_harness_name(isolated.name()));
    assert!(isolated.startup_name().ends_with(isolated.name()));

    let seen = isolated
        .run(desktop::current_thread_desktop_name)
        .unwrap()
        .unwrap();
    assert_eq!(seen, isolated.name());

    // The calling thread stayed where it was.
    let own = desktop::current_thread_desktop_name().unwrap();
    assert_ne!(own, isolated.name());
}

#[test]
fn every_desktop_gets_a_name_of_its_own() {
    let first = IsolatedDesktop::create().unwrap();
    let second = IsolatedDesktop::create().unwrap();
    assert_ne!(first.name(), second.name());
    let seen_on_second = second
        .run(desktop::current_thread_desktop_name)
        .unwrap()
        .unwrap();
    assert_eq!(seen_on_second, second.name());
}

#[test]
fn an_unmarked_desktop_is_hidden_but_not_a_harness_desktop() {
    let unmarked = IsolatedDesktop::create_unmarked().unwrap();
    assert!(!desktop::is_harness_name(unmarked.name()));
    let seen = unmarked
        .run(desktop::current_thread_desktop_name)
        .unwrap()
        .unwrap();
    assert_eq!(seen, unmarked.name());
}

#[test]
fn work_on_the_desktop_can_borrow_and_return_values() {
    let isolated = IsolatedDesktop::create().unwrap();
    let words = ["a", "b", "c"];
    let joined = isolated.run(|| words.join("-")).unwrap();
    assert_eq!(joined, "a-b-c");
}

#[test]
fn a_panic_on_the_desktop_reaches_the_caller() {
    let isolated = IsolatedDesktop::create().unwrap();
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        isolated.run(|| panic!("raised on the harness thread, on purpose"))
    }));
    assert!(outcome.is_err());
    // The desktop is still usable afterwards.
    assert_eq!(isolated.run(|| 7).unwrap(), 7);
}

#[test]
fn a_window_on_the_desktop_answers_messages_and_stays_out_of_sight() {
    let isolated = IsolatedDesktop::create().unwrap();
    let class = unique_class("messages");
    let harness_name = isolated.name().to_owned();

    isolated
        .run(|| {
            // Nothing below may run anywhere but on the hidden desktop.
            let here = desktop::current_thread_desktop_name().unwrap();
            assert_eq!(here, harness_name);

            let probe = Probe::create(&class);
            assert!(!probe.is_visible());

            // The window exists for this thread, on the hidden desktop.
            assert!(sees_window(&class));
            // A thread on the desktop the test started on cannot find it.
            let class_for_outsider = class.clone();
            let outsider_sees_it = thread::spawn(move || {
                let outside = desktop::current_thread_desktop_name().unwrap();
                assert!(!desktop::is_harness_name(&outside));
                sees_window(&class_for_outsider)
            })
            .join()
            .unwrap();
            assert!(!outsider_sees_it);

            // A question and its answer, straight to the window.
            assert_eq!(probe.add(40, 2), 42);

            // And a message through the queue and the message loop.
            assert_eq!(pump_messages(), None);
            probe.post_quit(9);
            assert_eq!(pump_messages(), Some(9));
        })
        .unwrap();
}

#[test]
fn windows_are_gone_when_the_work_is_done() {
    let isolated = IsolatedDesktop::create().unwrap();
    let class = unique_class("cleanup");
    let seen_while_alive = isolated
        .run(|| {
            let _probe = Probe::create(&class);
            sees_window(&class)
        })
        .unwrap();
    assert!(seen_while_alive);
    let seen_afterwards = isolated.run(|| sees_window(&class)).unwrap();
    assert!(!seen_afterwards);
}

#[test]
fn a_process_shows_a_window_once_it_is_visible() {
    let isolated = IsolatedDesktop::create().unwrap();
    let class = unique_class("shows");
    let harness_name = isolated.name().to_owned();
    isolated
        .run(|| {
            // The window below is made visible, so this may never run on
            // the desktop of the user.
            let here = desktop::current_thread_desktop_name().unwrap();
            assert_eq!(here, harness_name);

            let own = std::process::id();
            let probe = Probe::create(&class);
            assert!(!windows_list::shows(own, &class));
            // SAFETY: the window is alive and belongs to this thread.
            let _ = unsafe { ShowWindow(probe.window, SW_SHOWNOACTIVATE) };
            assert!(windows_list::shows(own, &class));
            assert!(!windows_list::shows(own, "OpusApp"));
            assert!(!windows_list::shows(u32::MAX, &class));
        })
        .unwrap();
}
