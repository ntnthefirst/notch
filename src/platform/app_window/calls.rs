//! The calls on an ordinary window.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND, DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLACKNESS, BeginPaint, BitBlt, ClientToScreen,
    DIB_RGB_COLORS, EndPaint, HDC, InvalidateRect, PAINTSTRUCT, PatBlt, SRCCOPY, ScreenToClient,
    StretchDIBits, UpdateWindow,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY,
    VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowPlacement, ICON_BIG, ICON_SMALL, IsZoomed, SW_HIDE, SW_MAXIMIZE,
    SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPlacement, SetWindowPos, SetWindowTextW,
    ShowWindow, WINDOWPLACEMENT, WM_SETICON,
};
use windows::core::HSTRING;

use super::event::Ground;
use super::outline;
use crate::platform::icon::Icon;
use crate::platform::layered::Surface;
use crate::platform::px::{PxPoint, PxRect, PxSize};
use crate::platform::window::WindowId;
use crate::theme::Color;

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

/// Whether the window fills its display.
pub fn is_maximized(window: WindowId) -> bool {
    // SAFETY: the call checks the window itself.
    unsafe { IsZoomed(window.hwnd()) }.as_bool()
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

/// Has the window paint what is due now, and not when it has time.
pub fn update(window: WindowId) {
    // SAFETY: the call checks the window itself.
    let _ = unsafe { UpdateWindow(window.hwnd()) };
}

/// Answers `WM_PAINT` with the picture on `surface`, or with nothing. The
/// first row stays clear where Windows draws its line along the window.
pub fn paint(window: WindowId, surface: Option<&Surface>) {
    let line = i32::from(outline::has_top_line(window));
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: `paint` is valid for the write. `EndPaint` follows on every
    // path. The context of the surface holds a bitmap of its size.
    unsafe {
        let dc = BeginPaint(window.hwnd(), &mut paint);
        if let Some(surface) = surface
            && !dc.is_invalid()
        {
            let PxSize { width, height } = surface.size();
            // Black without opacity: what Windows draws shows through.
            let _ = PatBlt(dc, 0, 0, width, line, BLACKNESS);
            let (from, rows) = (surface.dc(), height - line);
            let _ = BitBlt(dc, 0, line, width, rows, from, 0, line, SRCCOPY);
        }
        let _ = EndPaint(window.hwnd(), &paint);
    }
}

/// Wipes the window in one colour before it is painted, so that nothing
/// else ever shows in it: not when it opens and not when it grows.
pub fn wipe(window: WindowId, ground: Ground, color: Color) {
    fill(ground.0, inside(window), color);
}

/// Fills a context from its corner. A brush would leave the pixels without
/// opacity, and the frame that Windows draws behind them would show.
fn fill(dc: HDC, size: PxSize, color: Color) {
    let byte = |channel: f32| (channel * 255.0).round() as u32;
    let pixel = 0xFF00_0000 | byte(color.r) << 16 | byte(color.g) << 8 | byte(color.b);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: 1,
            biHeight: 1,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let bits: *const u32 = &pixel;
    // SAFETY: the picture is the one pixel that `bits` points to, as the
    // header says, and both outlive the call.
    unsafe {
        StretchDIBits(
            dc,
            0,
            0,
            size.width,
            size.height,
            0,
            0,
            1,
            1,
            Some(bits.cast::<c_void>()),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        )
    };
}

/// Makes Windows say when the pointer leaves the inside of the window, or
/// its title bar, once.
pub fn watch_leave(window: WindowId, on_bar: bool) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: if on_bar {
            TME_LEAVE | TME_NONCLIENT
        } else {
            TME_LEAVE
        },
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

/// Has Windows draw what it still draws of the window dark or light, on
/// `ground`, and with round corners. Windows 10 knows only the first.
pub fn dress_frame(window: WindowId, dark: bool, ground: Color) {
    let byte = |channel: f32| (channel * 255.0).round() as u32;
    let packed = byte(ground.r) | byte(ground.g) << 8 | byte(ground.b) << 16;
    set_attribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(dark));
    set_attribute(window, DWMWA_CAPTION_COLOR, packed);
    set_attribute(
        window,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND.0 as u32,
    );
}

/// Sets one of the attributes that take four bytes.
fn set_attribute(window: WindowId, which: DWMWINDOWATTRIBUTE, value: u32) {
    let pointer: *const u32 = &value;
    // SAFETY: the attributes this is called with take a BOOL, a colour or
    // a number, all of four bytes, which `pointer` points to during the call.
    let _ = unsafe {
        DwmSetWindowAttribute(
            window.hwnd(),
            which,
            pointer.cast::<c_void>(),
            size_of::<u32>() as u32,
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

/// Sends what the pointer did at this pixel of the desktop as Windows
/// would, and returns the answer, for a test on a desktop nobody sees.
#[cfg(feature = "dev")]
pub fn send_at(window: WindowId, message: u32, code: usize, at: PxPoint) -> isize {
    let packed = (at.y as u16 as u32) << 16 | u32::from(at.x as u16);
    let lparam = LPARAM(packed as i32 as isize);
    // SAFETY: as for `send_key`.
    unsafe { SendMessageW(window.hwnd(), message, WPARAM(code), lparam).0 }
}

/// Whether the window is only a button on the taskbar, for a test.
#[cfg(feature = "dev")]
pub fn is_minimized(window: WindowId) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::IsIconic;
    // SAFETY: the call checks the window itself.
    unsafe { IsIconic(window.hwnd()) }.as_bool()
}

#[cfg(all(test, feature = "dev"))]
mod tests {
    use super::*;
    use crate::render::Factory;

    #[test]
    fn what_is_wiped_is_opaque_and_in_its_colour() {
        let size = PxSize::new(7, 5);
        let surface = Surface::new(&Factory::new().unwrap(), size, 1.0).unwrap();
        assert_eq!(surface.opacity_at(6, 4), Some(0));
        fill(surface.dc(), size, Color::rgb(244, 243, 240));
        for (x, y) in [(0, 0), (6, 4)] {
            assert_eq!(surface.pixel_at(x, y), Some([240, 243, 244, 255]));
        }
    }
}
