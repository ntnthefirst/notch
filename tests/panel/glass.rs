//! The panel as glass: the window with the blur below it. Whether the blur
//! shows is for eyes to judge, since nothing composes this desktop; that
//! the window behaves is not.

use std::rc::Rc;

use notch::look::{Chooser, Facts, LEAST_BUILD, Look};
use notch::panel::glass::GlassPresenter;
use notch::panel::rig::Rig;
use notch::platform::com::{Apartment, Threading};
use notch::platform::look_facts;
use notch::platform::px::PxPoint;
use notch::platform::window::{self, WindowId};
use notch::reveal::{Mode, State};
use notch::settings::appearance::Surface;
use notch::theme::reveal::{CLOSE_MS, REST_MS};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GW_HWNDNEXT, GetWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

use crate::support::{
    FAR_AWAY, FULL_HD, ON_NOTCH, ON_PANEL, SETTLE_MS, hwnd, monitor, on_a_hidden_desktop, rect_of,
    style_bits, windows_finds_it_at,
};

/// A frame of a screen of 60 Hz.
const FRAME_MS: u64 = 16;

/// Whether this Windows can do it at all. An older one gets the solid look
/// from the rule, and there is nothing to test.
fn can_be_glass() -> bool {
    look_facts::read()
        .build
        .is_some_and(|build| build >= LEAST_BUILD)
}

/// Everything in favour of glass, whatever this PC is set to.
fn chooser() -> Rc<Chooser> {
    Rc::new(Chooser::new(Surface::Automatic, Facts::IDEAL))
}

fn rig(chooser: &Rc<Chooser>, mode: Mode, test: &str) -> Rig {
    let class = format!("Notch.Test.Glass.{}.{test}", std::process::id());
    let presenter = GlassPresenter::new(Rc::clone(chooser)).unwrap();
    Rig::with_presenter(&class, monitor(FULL_HD, 96), mode, Box::new(presenter)).unwrap()
}

/// Opens the panel under the pointer.
fn open(rig: &Rig) {
    rig.panel.reveal();
    rig.pass(SETTLE_MS);
    rig.point_at(Some(ON_NOTCH));
    rig.pass(u64::from(REST_MS) + SETTLE_MS);
    assert_eq!(rig.panel.state(), State::Open);
}

/// The window with the blur that belongs to this panel.
fn backdrop_of(panel: WindowId) -> Option<WindowId> {
    window::find(&format!("Notch.Backdrop.{:x}", panel.raw()))
}

fn below(window: WindowId) -> Option<HWND> {
    // SAFETY: the call checks the window itself.
    unsafe { GetWindow(hwnd(window), GW_HWNDNEXT) }.ok()
}

#[test]
fn an_open_panel_has_the_blur_right_below_it() {
    if !can_be_glass() {
        return;
    }
    on_a_hidden_desktop(|| {
        let chooser = chooser();
        let rig = rig(&chooser, Mode::AlwaysVisible, "below");
        rig.pass(SETTLE_MS);
        let panel = rig.panel.id();
        assert_eq!(backdrop_of(panel), None, "the small notch is all black");
        open(&rig);
        // It would be solid had anything failed.
        assert_eq!(chooser.look(), Look::Glass);
        let backdrop = backdrop_of(panel).unwrap();
        assert!(window::is_visible(backdrop));
        assert_eq!(rect_of(backdrop), rect_of(panel));
        assert_eq!(below(panel), Some(hwnd(backdrop)));

        let (_, extended) = style_bits(backdrop);
        for wanted in [
            WS_EX_LAYERED,
            WS_EX_TRANSPARENT,
            WS_EX_TOPMOST,
            WS_EX_TOOLWINDOW,
            WS_EX_NOACTIVATE,
        ] {
            assert_eq!(extended & wanted.0, wanted.0);
        }
    });
}

#[test]
fn the_mouse_finds_the_panel_and_never_the_blur() {
    if !can_be_glass() {
        return;
    }
    on_a_hidden_desktop(|| {
        let rig = rig(&chooser(), Mode::AutoHide, "mouse");
        open(&rig);
        let panel = rig.panel.id();
        let backdrop = backdrop_of(panel).unwrap();
        assert!(windows_finds_it_at(panel, ON_PANEL));
        assert!(windows_finds_it_at(panel, PxPoint::new(960, 190)));
        // Beside and below the shell, inside both windows.
        for outside in [PxPoint::new(570, 100), PxPoint::new(960, 215)] {
            assert!(!windows_finds_it_at(panel, outside), "{outside:?}");
            assert!(!windows_finds_it_at(backdrop, outside), "{outside:?}");
        }
    });
}

#[test]
fn nothing_of_the_blur_is_left_when_the_panel_hides() {
    if !can_be_glass() {
        return;
    }
    on_a_hidden_desktop(|| {
        let rig = rig(&chooser(), Mode::AutoHide, "leftover");
        for _ in 0..3 {
            open(&rig);
            assert!(backdrop_of(rig.panel.id()).is_some());
            rig.point_at(Some(FAR_AWAY));
            rig.pass(20 * SETTLE_MS);
            assert_eq!(rig.panel.state(), State::Hidden);
            assert_eq!(backdrop_of(rig.panel.id()), None);
        }
    });
}

#[test]
fn another_thread_can_show_glass_once_the_first_is_gone() {
    // Windows unloads what makes the blur when the last thread that used
    // COM ends, unless it is kept.
    for thread in ["first", "second"] {
        on_a_hidden_desktop(|| {
            // As the thread of the app does, for the sake of drops. First of
            // all, or the question below keeps everything loaded by itself.
            let _com = Apartment::enter(Threading::Single).unwrap();
            if !can_be_glass() {
                return;
            }
            let chooser = chooser();
            let rig = rig(&chooser, Mode::AutoHide, thread);
            open(&rig);
            assert_eq!(chooser.look(), Look::Glass);
        });
    }
}

#[test]
fn a_window_that_came_between_is_passed_in_the_next_frame() {
    if !can_be_glass() {
        return;
    }
    on_a_hidden_desktop(|| {
        let rig = rig(&chooser(), Mode::AlwaysVisible, "between");
        open(&rig);
        let panel = rig.panel.id();
        let backdrop = backdrop_of(panel).unwrap();
        // The same as another window that is put on top, and then the panel.
        for window in [backdrop, panel, backdrop] {
            // SAFETY: both windows belong to this thread.
            unsafe {
                SetWindowPos(
                    hwnd(window),
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            }
            .unwrap();
        }
        assert_ne!(below(panel), Some(hwnd(backdrop)));
        // Any frame will do: the panel has just set off to close.
        rig.point_at(Some(FAR_AWAY));
        rig.pass(u64::from(CLOSE_MS) + 2 * FRAME_MS);
        assert!(window::is_visible(backdrop));
        assert_eq!(below(panel), Some(hwnd(backdrop)));
    });
}
