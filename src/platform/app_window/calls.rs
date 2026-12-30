//! The calls on an ordinary window.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, EndPaint, InvalidateRect, PAINTSTRUCT, SRCCOPY,
    ScreenToClient,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_CONTROL, VK_LWIN,
    VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowPlacement, GetWindowRect, ICON_BIG, ICON_SMALL, SW_HIDE, SW_MAXIMIZE,
    SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPlacement, SetWindowPos, SetWindowTextW,
    ShowWindow, WINDOWPLACEMENT, WM_SETICON,
};
use windows::core::HSTRING;

use crate::platform::icon::Icon;
use crate::platform::layered::Surface;
use crate::platform::px::{PxPoint, PxRect, PxSize};
use crate::platform::window::WindowId;

/// Where a window stands when it is not maximised or minimised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub rect: PxRect,
    pub maximized: bool,
}

/// Where Windows says the window stands.
pub fn placement(window: WindowId) -> Option<Placement> {
    let mut found = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure is valid for the write and says its size.
    unsafe { GetWindowPlacement(window.hwnd(), &mut found) }.ok()?;
    let r = found.rcNormalPosition;
    // Two is shown maximised; bit two of the flags says a minimised window
    // goes back to that.
    let maximized = found.showCmd == 3 || (found.flags.0 & 2 != 0);
    Some(Placement {
        rect: PxRect::new(r.left, r.top, r.right, r.bottom),
        maximized,
    })
}

/// Puts a hidden window in its place. It stays hidden. Windows moves a
/// place that no display shows back into view.
pub fn place(window: WindowId, rect: PxRect) {
    let wanted = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        showCmd: SW_HIDE.0 as u32,
        rcNormalPosition: RECT {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        },
        ..Default::default()
    };
    // SAFETY: the structure outlives the call and says its size.
    let _ = unsafe { SetWindowPlacement(window.hwnd(), &wanted) };
}

/// Moves and sizes the window as it is, without activating it.
pub fn move_to(window: WindowId, rect: PxRect) {
    // SAFETY: the call checks the window itself and takes plain numbers.
    let _ = unsafe {
        SetWindowPos(
            window.hwnd(),
            HWND::default(),
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

/// How much wider and higher the window is than its inside.
pub fn frame(window: WindowId) -> PxSize {
    let mut outer = RECT::default();
    // SAFETY: the rectangle is valid for the write.
    let _ = unsafe { GetWindowRect(window.hwnd(), &mut outer) };
    let inner = inside(window);
    PxSize::new(
        (outer.right - outer.left - inner.width).max(0),
        (outer.bottom - outer.top - inner.height).max(0),
    )
}

/// Shows the window filling its display.
pub fn maximize(window: WindowId) {
    // SAFETY: the call checks the window itself.
    let _ = unsafe { ShowWindow(window.hwnd(), SW_MAXIMIZE) };
}

/// The size of the inside of the window, in pixels.
pub fn inside(window: WindowId) -> PxSize {
    let mut rect = RECT::default();
    // SAFETY: the rectangle is valid for the write.
    let _ = unsafe { GetClientRect(window.hwnd(), &mut rect) };
    PxSize::new(rect.right - rect.left, rect.bottom - rect.top)
}

/// Where the inside of the window starts, on the desktop.
pub fn inside_origin(window: WindowId) -> PxPoint {
    let mut point = POINT::default();
    // SAFETY: the point is valid for the write.
    let _ = unsafe { ClientToScreen(window.hwnd(), &mut point) };
    PxPoint::new(point.x, point.y)
}

/// The pixel of the desktop as a pixel of the inside of the window.
pub fn to_inside(window: WindowId, at: PxPoint) -> PxPoint {
    let mut point = POINT { x: at.x, y: at.y };
    // SAFETY: the point is valid for the write.
    let _ = unsafe { ScreenToClient(window.hwnd(), &mut point) };
    PxPoint::new(point.x, point.y)
}

/// Pixels per inch of the display the window is on.
pub fn dpi(window: WindowId) -> u32 {
    // SAFETY: the call checks the window itself and answers zero for one
    // that is gone.
    unsafe { GetDpiForWindow(window.hwnd()) }
}

/// Asks for the window to be painted again.
pub fn invalidate(window: WindowId) {
    // SAFETY: the call checks the window itself; with no rectangle the
    // whole inside is meant.
    let _ = unsafe { InvalidateRect(window.hwnd(), None, false) };
}

/// Answers `WM_PAINT` with the picture on `surface`, or with nothing.
pub fn paint(window: WindowId, surface: Option<&Surface>) {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: `paint` is valid for the write. `EndPaint` follows on every
    // path. The context of the surface holds a bitmap of its size.
    unsafe {
        let dc = BeginPaint(window.hwnd(), &mut paint);
        if let Some(surface) = surface
            && !dc.is_invalid()
        {
            let size = surface.size();
            let _ = BitBlt(
                dc,
                0,
                0,
                size.width,
                size.height,
                surface.dc(),
                0,
                0,
                SRCCOPY,
            );
        }
        let _ = EndPaint(window.hwnd(), &paint);
    }
}

/// Makes Windows say when the pointer leaves the window, once.
pub fn watch_leave(window: WindowId) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: window.hwnd(),
        dwHoverTime: 0,
    };
    // SAFETY: the structure is valid and says its size.
    let _ = unsafe { TrackMouseEvent(&mut track) };
}

pub fn set_title(window: WindowId, title: &str) {
    // SAFETY: the string outlives the call, which checks the window.
    let _ = unsafe { SetWindowTextW(window.hwnd(), &HSTRING::from(title)) };
}

/// Gives the window its icons. They have to live as long as the window.
pub fn set_icons(window: WindowId, large: &Icon, small: &Icon) {
    for (which, icon) in [(ICON_BIG, large), (ICON_SMALL, small)] {
        let handle = icon.raw().0 as isize;
        // SAFETY: the message takes an icon handle, which the caller keeps
        // alive; the window does not take it over.
        unsafe {
            SendMessageW(
                window.hwnd(),
                WM_SETICON,
                WPARAM(which as usize),
                LPARAM(handle),
            )
        };
    }
}

/// Draws the title bar dark, or light. Older Windows ignores this.
pub fn set_dark_title(window: WindowId, dark: bool) {
    let value = i32::from(dark);
    let pointer: *const i32 = &value;
    // SAFETY: the attribute takes a BOOL, which `pointer` points to for
    // the length of the call.
    let _ = unsafe {
        DwmSetWindowAttribute(
            window.hwnd(),
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            pointer.cast::<c_void>(),
            size_of::<i32>() as u32,
        )
    };
}

/// Ctrl, Alt, Shift and the Windows key, as they were when the message
/// being handled was sent.
pub fn held() -> [bool; 4] {
    let down = |key: VIRTUAL_KEY| {
        // SAFETY: the call only reads the state of the keyboard of this
        // thread.
        unsafe { GetKeyState(i32::from(key.0)) < 0 }
    };
    [
        down(VK_CONTROL),
        down(VK_MENU),
        down(VK_SHIFT),
        down(VK_LWIN) || down(VK_RWIN),
    ]
}

/// Sends a key or a typed character as Windows would, for a test on a
/// desktop nobody sees.
#[cfg(feature = "dev")]
pub fn send_key(window: WindowId, message: u32, code: usize) {
    // SAFETY: key and character messages carry plain numbers only.
    unsafe { SendMessageW(window.hwnd(), message, WPARAM(code), LPARAM(0)) };
}
