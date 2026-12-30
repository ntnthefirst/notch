//! Facts about windows of any program, as far as Windows hands them to
//! everyone. Nothing here changes a window or reaches into its program.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MapWindowPoints, MonitorFromWindow,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::SHQueryUserNotificationState;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOTOWNER, GWL_STYLE, GetAncestor, GetClientRect, GetForegroundWindow, GetShellWindow,
    GetWindowLongW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    WS_CAPTION, WS_THICKFRAME,
};

/// Left, top, right and bottom, in pixels on screen.
pub type Edges = [i32; 4];

/// What Windows tells about one top-level window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    /// The number of the window, to ask about it again later.
    pub id: isize,
    /// The window at the root of the chain of owners; the window itself
    /// when nothing owns it.
    pub root_owner: isize,
    /// The part the program draws in.
    pub client: Edges,
    /// The whole monitor the window is on, or mostly on.
    pub monitor: Edges,
    pub visible: bool,
    pub minimized: bool,
    pub maximized: bool,
    /// Has a title bar, or a border to resize it by.
    pub framed: bool,
    /// Kept off screen by Windows while it still counts as visible.
    pub cloaked: bool,
    /// The process the window belongs to.
    pub process: u32,
}

/// The window in front, if there is one.
pub fn foreground() -> Option<Facts> {
    // SAFETY: the call has no preconditions.
    of(unsafe { GetForegroundWindow() })
}

/// The window with this number as it is now, if it still exists.
pub fn window(id: isize) -> Option<Facts> {
    of(HWND(id as *mut c_void))
}

/// The process that shows the desktop, if a shell is running.
pub fn shell_process() -> Option<u32> {
    // SAFETY: the call has no preconditions.
    let desktop = unsafe { GetShellWindow() };
    process_of(desktop)
}

/// The process this code runs in.
pub fn own_process() -> u32 {
    // SAFETY: the call has no preconditions and cannot fail.
    unsafe { GetCurrentProcessId() }
}

/// What Windows says the user is doing: the number of one of its
/// notification states. `None` when it will not say.
pub fn user_notification_state() -> Option<i32> {
    // SAFETY: the call has no preconditions.
    unsafe { SHQueryUserNotificationState() }
        .ok()
        .map(|state| state.0)
}

fn of(window: HWND) -> Option<Facts> {
    // SAFETY: each of these calls takes any value for a window and
    // answers "no" or nothing for one that does not exist. A window that
    // goes away between two calls gives facts that are stale at worst.
    unsafe {
        if window.is_invalid() || !IsWindow(window).as_bool() {
            return None;
        }
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        Some(Facts {
            id: window.0 as isize,
            root_owner: GetAncestor(window, GA_ROOTOWNER).0 as isize,
            client: client_on_screen(window)?,
            monitor: monitor_of(window)?,
            visible: IsWindowVisible(window).as_bool(),
            minimized: IsIconic(window).as_bool(),
            maximized: IsZoomed(window).as_bool(),
            framed: has_frame(style),
            cloaked: is_cloaked(window),
            process: process_of(window)?,
        })
    }
}

/// Whether a window style has a title bar or a border to resize by.
fn has_frame(style: u32) -> bool {
    // A title bar is two bits that each mean something else alone.
    style & WS_CAPTION.0 == WS_CAPTION.0 || style & WS_THICKFRAME.0 != 0
}

fn client_on_screen(window: HWND) -> Option<Edges> {
    let mut client = RECT::default();
    // SAFETY: `client` is valid for the write.
    unsafe { GetClientRect(window, &mut client) }.ok()?;
    let mut corners = [
        POINT {
            x: client.left,
            y: client.top,
        },
        POINT {
            x: client.right,
            y: client.bottom,
        },
    ];
    // SAFETY: the points are valid for reads and writes; a null target
    // means the screen. A window at the origin of the screen makes the
    // call answer zero, like a failure, so the answer is not used.
    unsafe { MapWindowPoints(window, HWND::default(), &mut corners) };
    let [a, b] = corners;
    // A window laid out from right to left has its corners swapped.
    Some([a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)])
}

fn monitor_of(window: HWND) -> Option<Edges> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: with this flag there is always a monitor to name, and
    // `info` states its own size and is valid for the write.
    let found = unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info)
    };
    let whole = info.rcMonitor;
    found
        .as_bool()
        .then_some([whole.left, whole.top, whole.right, whole.bottom])
}

fn is_cloaked(window: HWND) -> bool {
    let mut cloaked = 0_u32;
    // SAFETY: the attribute is a 32-bit number, and `cloaked` is valid
    // for a write of the size that is passed along.
    let asked = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    };
    asked.is_ok() && cloaked != 0
}

/// The process a window belongs to. Nothing for a window that is gone.
pub(super) fn process_of(window: HWND) -> Option<u32> {
    let mut process = 0_u32;
    // SAFETY: `process` is valid for the write; the call answers zero
    // for a window that does not exist.
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    (thread != 0 && process != 0).then_some(process)
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{WS_BORDER, WS_DLGFRAME, WS_POPUP};

    use super::*;

    #[test]
    fn a_title_bar_or_a_resize_border_is_a_frame() {
        assert!(has_frame(WS_CAPTION.0));
        assert!(has_frame(WS_THICKFRAME.0));
        assert!(has_frame(WS_CAPTION.0 | WS_THICKFRAME.0 | WS_POPUP.0));
    }

    #[test]
    fn half_a_title_bar_is_no_frame() {
        assert!(!has_frame(0));
        assert!(!has_frame(WS_POPUP.0));
        assert!(!has_frame(WS_BORDER.0));
        assert!(!has_frame(WS_DLGFRAME.0));
    }

    #[test]
    fn a_window_that_does_not_exist_has_no_facts() {
        assert_eq!(window(0), None);
        assert_eq!(window(-1), None);
    }

    #[test]
    fn this_process_has_a_number() {
        assert_ne!(own_process(), 0);
        assert_eq!(own_process(), std::process::id());
    }
}
