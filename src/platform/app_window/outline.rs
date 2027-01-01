//! The outline of the window: its title bar is taken away and everything
//! else Windows gives a window stays. The sides and the bottom keep the
//! unseen edges one resizes by, and the shadow, the round corners and the
//! thin line around it are still drawn by Windows.

use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GWL_STYLE, GetWindowLongW, IsZoomed, SM_CXPADDEDBORDER, SM_CXSIZEFRAME,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_NCCALCSIZE,
};

use crate::platform::app_bar;
use crate::platform::px::{PxRect, PxSize};
use crate::platform::window::WindowId;

/// How much of an edge a maximised window leaves free for a taskbar that
/// hides there, in pixels: enough for the pointer to fetch it.
const TASKBAR_STRIP: i32 = 2;

/// The four edges of a screen: left, top, right, bottom.
pub(super) type Edges = [bool; 4];

const fn from_rect(r: &RECT) -> PxRect {
    PxRect::new(r.left, r.top, r.right, r.bottom)
}

/// What is left of the window `outer` for the app to draw in. `standard` is
/// what Windows would leave, with a title bar. A maximised window sticks
/// out of its screen by the edge one resizes by, also at the top, and
/// `hiding` says where a hidden taskbar waits for it.
fn inside(outer: PxRect, standard: PxRect, maximized: Option<Edges>) -> PxRect {
    let Some([left, top, right, bottom]) = maximized else {
        return PxRect {
            top: outer.top,
            ..standard
        };
    };
    let edge = standard.left - outer.left;
    let strip = |hides: bool| if hides { TASKBAR_STRIP } else { 0 };
    PxRect::new(
        standard.left + strip(left),
        outer.top + edge + strip(top),
        standard.right - strip(right),
        standard.bottom - strip(bottom),
    )
}

/// Answers `WM_NCCALCSIZE`.
///
/// # Safety
///
/// The parameters have to be those of that message, sent by Windows or by
/// `SetWindowPos`: the second points to a rectangle.
pub(super) unsafe fn measure(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> Option<isize> {
    // Both forms of the message start with the rectangle of the window,
    // which becomes that of its inside.
    let rect = lparam.0 as *mut RECT;
    // SAFETY: the caller vouches for the pointer. It is read and written
    // as plain numbers and no reference is kept while Windows has it.
    unsafe {
        let outer = from_rect(rect.as_ref()?);
        DefWindowProcW(hwnd, WM_NCCALCSIZE, wparam, lparam);
        let standard = from_rect(rect.as_ref()?);
        let maximized = IsZoomed(hwnd).as_bool().then(|| hiding_taskbars(hwnd));
        let inside = inside(outer, standard, maximized);
        *rect = RECT {
            left: inside.left,
            top: inside.top,
            right: inside.right,
            bottom: inside.bottom.max(inside.top),
        };
    }
    Some(0)
}

/// The edges of the screen of the window at which a taskbar hides itself.
fn hiding_taskbars(hwnd: HWND) -> Edges {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the calls check the window themselves, and `info` is valid
    // for the write and says its own size.
    let found = unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info)
    };
    if found.as_bool() {
        app_bar::hiding_on(info.rcMonitor)
    } else {
        [false; 4]
    }
}

/// How much wider and higher the window is than its inside, when it is not
/// maximised.
pub fn frame(window: WindowId) -> PxSize {
    // SAFETY: the calls check the window themselves and take plain numbers.
    let edge = unsafe {
        let dpi = GetDpiForWindow(window.hwnd());
        GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    };
    PxSize::new(2 * edge, edge)
}

/// Makes Windows measure the window again, now that the app answers.
pub fn remeasure(window: WindowId) {
    let same = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
    // SAFETY: the call checks the window itself; with these flags the
    // numbers are not looked at.
    let _ = unsafe { SetWindowPos(window.hwnd(), HWND::default(), 0, 0, 0, 0, same) };
}

/// Whether Windows draws its thin line in the first row of the inside.
pub fn has_top_line(window: WindowId) -> bool {
    // SAFETY: the call checks the window itself.
    !unsafe { IsZoomed(window.hwnd()) }.as_bool()
}

/// Lets Windows draw the top of its frame behind the inside of the window,
/// where the app leaves one clear row for the thin line along it. Less than
/// the whole top leaves Windows 10 with a see-through row in a window that
/// is not active.
pub fn extend_top(window: WindowId) {
    let mut frame = RECT::default();
    if has_top_line(window) {
        // SAFETY: the calls check the window themselves, and the rectangle
        // is valid for the write.
        let _ = unsafe {
            let style = WINDOW_STYLE(GetWindowLongW(window.hwnd(), GWL_STYLE) as u32);
            let dpi = GetDpiForWindow(window.hwnd());
            let no_menu = BOOL::from(false);
            AdjustWindowRectExForDpi(&mut frame, style, no_menu, WINDOW_EX_STYLE(0), dpi)
        };
    }
    let margins = MARGINS {
        cyTopHeight: -frame.top,
        ..Default::default()
    };
    // SAFETY: the margins outlive the call, which checks the window.
    let _ = unsafe { DwmExtendFrameIntoClientArea(window.hwnd(), &margins) };
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOWHERE: Edges = [false; 4];

    #[test]
    fn only_the_title_bar_goes() {
        let outer = PxRect::new(100, 100, 900, 700);
        let standard = PxRect::new(108, 131, 892, 692);
        let left = inside(outer, standard, None);
        assert_eq!(left, PxRect::new(108, 100, 892, 692));
    }

    #[test]
    fn maximised_it_fills_the_screen_and_not_more() {
        // Windows places it eight pixels outside a screen of 1920 by 1040.
        let outer = PxRect::new(-8, -8, 1928, 1048);
        let standard = PxRect::new(0, 23, 1920, 1040);
        let whole = inside(outer, standard, Some(NOWHERE));
        assert_eq!(whole, PxRect::new(0, 0, 1920, 1040));
    }

    #[test]
    fn a_hidden_taskbar_keeps_its_strip_on_its_own_edge() {
        let outer = PxRect::new(-8, -8, 1928, 1088);
        let standard = PxRect::new(0, 23, 1920, 1080);
        let on = |edge: usize| {
            let mut edges = NOWHERE;
            edges[edge] = true;
            inside(outer, standard, Some(edges))
        };
        assert_eq!(on(0), PxRect::new(2, 0, 1920, 1080));
        assert_eq!(on(1), PxRect::new(0, 2, 1920, 1080));
        assert_eq!(on(2), PxRect::new(0, 0, 1918, 1080));
        assert_eq!(on(3), PxRect::new(0, 0, 1920, 1078));
    }
}
