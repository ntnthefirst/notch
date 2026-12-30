//! What needs a window or the drag picture of the shell. Both exist only
//! on a desktop that is never shown, so nothing here can reach the screen.

use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;

use windows::Win32::Foundation::{
    DRAGDROP_E_ALREADYREGISTERED, DRAGDROP_E_NOTREGISTERED, ERROR_BUSY, HINSTANCE, HWND, LPARAM,
    LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{DROPEFFECT_COPY, RevokeDragDrop};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HMENU, IsWindowVisible, RegisterClassW,
    UnregisterClassW, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR};

use super::super::ole::Ole;
use super::super::picture;
use super::super::read;
use super::super::source::FileDrag;
use super::super::target::{DropEvent, DropRegistration};
use super::{EVERYTHING, Recorder, at, enter, files, leave, let_go, listed, over, references};
use crate::dev::desktop::IsolatedDesktop;
use crate::platform::bitmap::Pixels;
use crate::platform::com::thread_is_in_com;
use crate::shelf::payload::{Feedback, Payload};

static WINDOWS_MADE: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn plain_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: the arguments are passed on exactly as Windows gave them.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// A window that is never shown, on the desktop of the thread that makes
/// it. Dropping it removes the window and its class.
struct Window {
    class: HSTRING,
    module: HINSTANCE,
    handle: HWND,
}

impl Window {
    fn create() -> Self {
        // Tests run side by side in one process, which shares its window
        // classes.
        let number = WINDOWS_MADE.fetch_add(1, Ordering::Relaxed);
        let class = HSTRING::from(format!("NotchDropTest-{number}"));
        // SAFETY: with no name the call returns the module of this
        // process, which stays loaded.
        let module: HINSTANCE = unsafe { GetModuleHandleW(PCWSTR::null()) }.unwrap().into();
        let description = WNDCLASSW {
            lpfnWndProc: Some(plain_proc),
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
        let handle = unsafe {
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
            handle,
        }
    }

    fn is_visible(&self) -> bool {
        // SAFETY: the window is alive until this value is dropped.
        unsafe { IsWindowVisible(self.handle) }.as_bool()
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the window and its class were created by this value, on
        // this thread, and are not used after this.
        unsafe {
            let _ = DestroyWindow(self.handle);
            let _ = UnregisterClassW(&self.class, self.module);
        }
    }
}

/// Runs a test on a thread of a desktop that is never shown, while no
/// other thread uses the drag picture of the shell.
fn hidden(test: impl FnOnce() + Send) {
    let desktop = IsolatedDesktop::create().unwrap();
    let in_turn = || {
        let _turn = picture::wait_for_turn();
        test();
    };
    desktop.run(in_turn).unwrap();
}

/// A picture whose pixels are not all alike.
fn pixels(width: u32, height: u32) -> Pixels {
    let count = width as usize * height as usize;
    let bgra = (0..count).flat_map(|index| [index as u8 / 2, 40, 90, 255]);
    Pixels::new(width, height, bgra.collect()).unwrap()
}

#[test]
fn a_window_takes_drops_until_its_registration_is_dropped() {
    hidden(|| {
        let ole = Ole::initialise().unwrap();
        let window = Window::create();
        let recorder = Recorder::new(Feedback::Copy);
        let registration =
            DropRegistration::register(window.handle, recorder.handler(), &ole).unwrap();
        assert!(recorder.is_held());
        assert!(!window.is_visible());

        // A window takes one registration, and a refused one changes
        // nothing about the first.
        let late = Recorder::new(Feedback::Copy);
        let refused = DropRegistration::register(window.handle, late.handler(), &ole);
        assert_eq!(
            refused.map(drop).unwrap_err().code(),
            DRAGDROP_E_ALREADYREGISTERED
        );
        assert!(!late.is_held());
        assert!(recorder.is_held());

        drop(registration);
        assert!(!recorder.is_held());
        // SAFETY: the window is alive and OLE is initialised on this
        // thread. Nothing is registered any more, which is the point.
        let nothing_left = unsafe { RevokeDragDrop(window.handle) };
        assert_eq!(nothing_left.unwrap_err().code(), DRAGDROP_E_NOTREGISTERED);

        drop(window);
        drop(ole);
        assert!(!thread_is_in_com());
    });
}

#[test]
fn a_window_can_be_registered_again_after_it_was_let_go() {
    hidden(|| {
        let ole = Ole::initialise().unwrap();
        let window = Window::create();
        for _ in 0..3 {
            let recorder = Recorder::new(Feedback::Copy);
            let registration = DropRegistration::register(window.handle, recorder.handler(), &ole);
            assert!(registration.is_ok());
            assert!(recorder.is_held());
            drop(registration);
            assert!(!recorder.is_held());
        }
        drop(window);
        drop(ole);
        assert!(!thread_is_in_com());
    });
}

#[test]
fn the_shell_takes_a_picture_for_the_drag() {
    hidden(|| {
        let dragged = files(&["a.png", "b.pdf"]);
        let drag = FileDrag::new(&dragged).unwrap();
        let before = listed(drag.data()).len();
        drag.set_picture(&pixels(48, 32), (24, 16)).unwrap();
        // The shell keeps the picture in the data object of the drag, and
        // nothing else of it stays behind.
        assert!(listed(drag.data()).len() > before);
        assert_eq!(references(drag.data()), 1);
        assert_eq!(read::payload(drag.data()), Some(Payload::Files(dragged)));
        drop(drag);
        assert!(!thread_is_in_com());
    });
}

#[test]
fn a_drag_with_a_picture_passes_over_a_window_and_drops() {
    hidden(|| {
        let ole = Ole::initialise().unwrap();
        let window = Window::create();
        let recorder = Recorder::new(Feedback::Copy);
        let target = recorder.target_for(Some(window.handle));
        let dragged = files(&["a.png"]);
        let drag = FileDrag::new(&dragged).unwrap();
        drag.set_picture(&pixels(32, 32), (16, 16)).unwrap();
        let data = drag.data();

        assert_eq!(
            enter(&target, data, at(10, 10), EVERYTHING),
            DROPEFFECT_COPY
        );
        assert_eq!(over(&target, at(12, 12), EVERYTHING), DROPEFFECT_COPY);
        leave(&target);
        assert_eq!(
            enter(&target, data, at(14, 14), EVERYTHING),
            DROPEFFECT_COPY
        );
        assert_eq!(
            let_go(&target, data, at(16, 16), EVERYTHING),
            DROPEFFECT_COPY
        );

        let events = recorder.take();
        assert_eq!(events.len(), 5);
        assert_eq!(events[2], DropEvent::Leave);
        assert!(
            matches!(&events[4], DropEvent::Drop { payload: Payload::Files(paths), .. } if *paths == dragged)
        );
        assert!(!window.is_visible());

        drop(target);
        assert!(!recorder.is_held());
        assert_eq!(references(data), 1);
        drop(drag);
        drop(window);
        drop(ole);
        assert!(!thread_is_in_com());
    });
}

#[test]
fn a_target_that_goes_during_a_drag_ends_it_for_the_shell_too() {
    hidden(|| {
        let ole = Ole::initialise().unwrap();
        let window = Window::create();
        let target = Recorder::new(Feedback::Copy).target_for(Some(window.handle));
        let drag = FileDrag::new(&files(&["a.png"])).unwrap();
        drag.set_picture(&pixels(32, 32), (16, 16)).unwrap();
        enter(&target, drag.data(), at(10, 10), EVERYTHING);
        // The shell keeps the data for as long as it shows the picture.
        assert!(references(drag.data()) > 1);
        drop(target);
        assert_eq!(references(drag.data()), 1);
        drop(drag);
        drop(window);
        drop(ole);
    });
}

/// Without turns this brings the process down: the shell copies the
/// picture of one thread with the size of the other.
#[test]
fn two_threads_with_pictures_of_their_own_never_meet_in_the_shell() {
    const PICTURES: usize = 50;
    let desktop = IsolatedDesktop::create().unwrap();
    let give = |side: u32| {
        let picture = pixels(side, side);
        let mut given = 0;
        while given < PICTURES {
            let drag = FileDrag::new(&files(&["a.png"])).unwrap();
            match drag.set_picture(&picture, (0, 0)) {
                Ok(()) => given += 1,
                // The other thread, or another test, has the turn.
                Err(refused) => {
                    assert_eq!(refused.code(), ERROR_BUSY.to_hresult());
                    drop(picture::wait_for_turn());
                }
            }
        }
    };
    thread::scope(|scope| {
        for side in [16, 216] {
            let (desktop, give) = (&desktop, &give);
            scope.spawn(move || desktop.run(|| give(side)).unwrap());
        }
    });
}
