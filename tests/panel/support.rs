//! What every test of the panel window needs: a hidden desktop, a rig on
//! it, and a few questions to ask Windows about the window.

use std::ffi::c_void;

use notch::dev::desktop::IsolatedDesktop;
use notch::panel::rig::Rig;
use notch::platform::display::Monitor;
use notch::platform::px::{PxPoint, PxRect};
use notch::platform::window::WindowId;
use notch::reveal::{Mode, State};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, GetWindowRect, WindowFromPoint,
};

pub const FULL_HD: PxRect = PxRect::new(0, 0, 1920, 1080);
/// Places on a full HD monitor without scaling.
pub const ON_EDGE: PxPoint = PxPoint::new(960, 0);
pub const ON_NOTCH: PxPoint = PxPoint::new(960, 16);
pub const ON_PANEL: PxPoint = PxPoint::new(700, 150);
pub const FAR_AWAY: PxPoint = PxPoint::new(200, 800);
/// The middle of the small notch, counted from the corner of the window.
pub const NOTCH_IN_WINDOW: PxPoint = PxPoint::new(400, 16);
/// Long enough for any animation to come to rest.
pub const SETTLE_MS: u64 = 1500;

pub fn monitor(bounds: PxRect, dpi: u32) -> Monitor {
    Monitor {
        bounds,
        work: bounds,
        dpi,
    }
}

/// Runs a test on a desktop of its own.
pub fn on_a_hidden_desktop(test: impl FnOnce() + Send) {
    IsolatedDesktop::create().unwrap().run(test).unwrap();
}

pub fn rig_on(monitor: Monitor, mode: Mode, test: &str) -> Rig {
    let class = format!("Notch.Test.Panel.{}.{test}", std::process::id());
    Rig::new(&class, monitor, mode).unwrap()
}

pub fn rig(mode: Mode, test: &str) -> Rig {
    rig_on(monitor(FULL_HD, 96), mode, test)
}

/// A rig with the small notch out and at rest.
pub fn small(test: &str) -> Rig {
    let rig = rig(Mode::AlwaysVisible, test);
    rig.pass(SETTLE_MS);
    assert_eq!(rig.panel.state(), State::Small);
    rig
}

pub fn hwnd(window: WindowId) -> HWND {
    HWND(window.raw() as *mut c_void)
}

pub fn rect_of(window: WindowId) -> PxRect {
    let mut rect = RECT::default();
    // SAFETY: `rect` is valid for the write, and the call checks the window.
    unsafe { GetWindowRect(hwnd(window), &mut rect) }.unwrap();
    PxRect::new(rect.left, rect.top, rect.right, rect.bottom)
}

/// Whether Windows finds the panel at this pixel, as it does for a click.
pub fn windows_finds_it_at(window: WindowId, at: PxPoint) -> bool {
    // SAFETY: the call takes a plain point.
    unsafe { WindowFromPoint(POINT { x: at.x, y: at.y }) == hwnd(window) }
}

pub fn style_bits(window: WindowId) -> (u32, u32) {
    // SAFETY: both calls only read numbers of the window, which they check.
    unsafe {
        (
            GetWindowLongPtrW(hwnd(window), GWL_STYLE) as u32,
            GetWindowLongPtrW(hwnd(window), GWL_EXSTYLE) as u32,
        )
    }
}
