//! The monitors, their scaling, the cursor, the main button of the mouse,
//! and the animation setting.

use std::ffi::c_void;

use windows::Win32::Foundation::{BOOL, POINT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_SWAPBUTTON, SPI_GETCLIENTAREAANIMATION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

use super::px::{PxPoint, PxRect};

/// The resolution at which one DIP is one pixel.
pub const BASE_DPI: u32 = 96;

/// A monitor as Windows describes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// The whole screen, on the desktop.
    pub bounds: PxRect,
    /// The part of it that the taskbar and other docked bars leave free.
    pub work: PxRect,
    /// Pixels per inch at the scaling the user chose: 96 at 100%.
    pub dpi: u32,
}

/// Tells Windows that this process places and draws its windows in real
/// pixels on every monitor, whatever their scaling. Call it before the
/// first window exists.
///
/// The program file says the same in its manifest, and what the manifest
/// says counts. This call is for a program that was built without one.
pub fn use_real_pixels() {
    // SAFETY: the call only sets a flag of the process. Windows refuses
    // it when the manifest has set the flag already, and the process then
    // keeps what the manifest gave it: nothing went wrong.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// The primary monitor, or nothing while Windows has none to offer, as can
/// happen for a moment when displays are being connected.
pub fn primary_monitor() -> Option<Monitor> {
    // SAFETY: the call takes a plain point. With this flag it always
    // returns a monitor when one exists; the origin is on the primary one.
    let handle = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
    if handle.is_invalid() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is valid for the write and carries its own size.
    if !unsafe { GetMonitorInfoW(handle, &mut info) }.as_bool() {
        return None;
    }
    let (mut dpi, mut dpi_y) = (BASE_DPI, BASE_DPI);
    // SAFETY: both numbers are valid for the write. On failure they keep
    // the value for an unscaled monitor.
    let _ = unsafe { GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) };
    let rect = |r: windows::Win32::Foundation::RECT| PxRect::new(r.left, r.top, r.right, r.bottom);
    Some(Monitor {
        bounds: rect(info.rcMonitor),
        work: rect(info.rcWork),
        dpi,
    })
}

/// Where the cursor is on the desktop. Nothing when Windows will not say,
/// as on the lock screen and on a desktop that is not shown.
pub fn cursor() -> Option<PxPoint> {
    let mut point = POINT::default();
    // SAFETY: `point` is valid for the write.
    unsafe { GetCursorPos(&mut point) }.ok()?;
    Some(PxPoint::new(point.x, point.y))
}

/// Whether the main button of the mouse is held down right now: the left
/// one, or the right one for someone who swapped them. Windows says "no" on
/// a desktop that is not shown.
pub fn primary_button_down() -> bool {
    // SAFETY: both calls take plain values and have no preconditions.
    unsafe {
        let button = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
            VK_LBUTTON
        } else {
            VK_RBUTTON
        };
        // The highest bit is set while the button is down, which makes the
        // number negative.
        GetAsyncKeyState(i32::from(button.0)) < 0
    }
}

/// Whether Windows is set to animate what happens inside windows. When the
/// setting cannot be read, it is taken to be on, as it is by default.
pub fn animations_enabled() -> bool {
    let mut enabled = BOOL::from(true);
    // SAFETY: this setting is read into a BOOL, which `enabled` is, and the
    // pointer is valid for the write.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut enabled).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_err() || enabled.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_primary_monitor_starts_at_the_origin_and_holds_its_work_area() {
        let monitor = primary_monitor().unwrap();
        assert_eq!(monitor.bounds.origin(), PxPoint::new(0, 0));
        assert!(monitor.bounds.width() > 0 && monitor.bounds.height() > 0);
        assert!(monitor.work.left >= monitor.bounds.left);
        assert!(monitor.work.top >= monitor.bounds.top);
        assert!(monitor.work.right <= monitor.bounds.right);
        assert!(monitor.work.bottom <= monitor.bounds.bottom);
        assert!(monitor.dpi >= BASE_DPI);
    }

    #[test]
    fn the_button_of_the_mouse_can_be_read() {
        // Either answer is fine: someone may be using the mouse.
        let _ = primary_button_down();
    }

    #[test]
    fn the_animation_setting_can_be_read() {
        // Either answer is fine; reading it must not fail or crash.
        let _ = animations_enabled();
    }
}
