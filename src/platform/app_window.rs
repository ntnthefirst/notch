//! An ordinary window of the app: taskbar button, a size the user can
//! change within limits, everything Windows does with a window. All of its
//! pixels are drawn by the app, the title bar included: the app says where
//! in its picture that is, and Windows treats it as its own.

mod calls;
mod event;
mod menu;
mod outline;
mod part;

use std::cell::Cell;
use std::rc::Rc;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, HMENU,
    HTCAPTION, HTCLIENT, IDC_ARROW, LoadCursorW, MINMAXINFO, RegisterClassExW, SetWindowLongPtrW,
    UnregisterClassW, WINDOW_EX_STYLE, WM_GETMINMAXINFO, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST,
    WM_NCRBUTTONUP, WM_SYSCOMMAND, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{Error, HSTRING, PCWSTR, Result};

pub use calls::*;
pub use event::{Event, Ground, Pointer};
pub use menu::{Command, command};
pub use outline::{extend_top, frame, remeasure};
pub use part::Part;

use super::px::PxPoint;
use super::window::WindowId;

/// Answers what happens to the window.
pub trait Handler {
    /// `None` leaves the answer to Windows. Windows can bring an event
    /// while an earlier one is still being handled.
    fn event(&self, window: WindowId, event: Event) -> Option<isize>;

    /// The smallest the window may be made, its frame included, in pixels.
    fn smallest(&self, window: WindowId) -> Option<(i32, i32)>;

    /// What lies at this pixel of the inside of the window.
    fn part(&self, window: WindowId, at: PxPoint) -> Part;
}

/// What the user data of a window points at.
struct Slot {
    handler: Rc<dyn Handler>,
    /// Cleared when Windows has destroyed the window.
    alive: Cell<bool>,
}

/// A window and its class, both gone on drop. It stays on the thread that
/// created it.
pub struct AppWindow {
    id: WindowId,
    slot: *mut Slot,
    class: HSTRING,
    module: HINSTANCE,
}

impl AppWindow {
    /// Creates a hidden window with `title`, registering `class` for it.
    pub fn create(class: &str, title: &str, handler: Rc<dyn Handler>) -> Result<Self> {
        // SAFETY: with no name the call returns the module of this process,
        // which stays loaded for as long as the process runs.
        let module: HINSTANCE = unsafe { GetModuleHandleW(PCWSTR::null()) }?.into();
        // SAFETY: with no module the call loads a cursor of Windows itself.
        let cursor = unsafe { LoadCursorW(HINSTANCE::default(), IDC_ARROW) }?;
        let class = HSTRING::from(class);
        let description = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(trampoline),
            hInstance: module,
            hCursor: cursor,
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        // SAFETY: the description and the name outlive the call, and the
        // window procedure is a function of this binary.
        if unsafe { RegisterClassExW(&description) } == 0 {
            return Err(Error::from_win32());
        }
        let title = HSTRING::from(title);
        // SAFETY: the class is registered and both strings outlive the
        // call. The window has no owner and no menu, and starts hidden.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                &class,
                &title,
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                0,
                0,
                HWND::default(),
                HMENU::default(),
                module,
                None,
            )
        };
        let hwnd = hwnd.inspect_err(|_| {
            // SAFETY: the class was registered above and has no window.
            let _ = unsafe { UnregisterClassW(&class, module) };
        })?;
        let slot = Box::into_raw(Box::new(Slot {
            handler,
            alive: Cell::new(true),
        }));
        // SAFETY: the window was created just above, on this thread. The
        // slot stays allocated until `drop` has taken it out of the window.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, slot as isize) };
        Ok(Self {
            id: WindowId::from_raw(hwnd.0 as isize),
            slot,
            class,
            module,
        })
    }

    pub fn id(&self) -> WindowId {
        self.id
    }

    /// Whether the window still exists.
    pub fn is_alive(&self) -> bool {
        // SAFETY: the slot lives as long as this value.
        unsafe { (*self.slot).alive.get() }
    }
}

impl Drop for AppWindow {
    fn drop(&mut self) {
        // SAFETY: the slot was allocated in `create` and is freed only
        // here. The user data is cleared before the window is destroyed,
        // so no later message reaches the slot; a window that is gone
        // already is left alone. The class goes after its window.
        unsafe {
            if (*self.slot).alive.get() {
                SetWindowLongPtrW(self.id.hwnd(), GWLP_USERDATA, 0);
                let _ = DestroyWindow(self.id.hwnd());
            }
            drop(Box::from_raw(self.slot));
            let _ = UnregisterClassW(&self.class, self.module);
        }
    }
}

unsafe extern "system" fn trampoline(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows calls this for a live window of our class. Its user
    // data is null until `create` stores a pointer to a slot, and that
    // slot stays allocated until `drop` has cleared the user data again.
    let slot = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Slot).as_ref() };
    let window = WindowId::from_raw(hwnd.0 as isize);
    let reply = slot.and_then(|slot| {
        if message == WM_NCDESTROY {
            slot.alive.set(false);
        }
        // SAFETY: as above, the parameters are as Windows sent them.
        if let Some(reply) = unsafe { as_a_frame(hwnd, message, wparam, lparam, slot) } {
            return Some(reply);
        }
        // SAFETY: the arguments are those of the message being handled.
        let event = unsafe { event::read(message, wparam, lparam) }?;
        slot.handler.event(window, event)
    });
    match reply {
        Some(value) => LRESULT(value),
        // SAFETY: the arguments are passed on exactly as Windows gave them.
        None => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

/// Answers the messages that make the picture of the app into a window:
/// how large it is, what lies where, its menu.
///
/// # Safety
///
/// The parameters have to be those Windows sent with the message.
unsafe fn as_a_frame(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    slot: &Slot,
) -> Option<isize> {
    let window = WindowId::from_raw(hwnd.0 as isize);
    match message {
        WM_GETMINMAXINFO => {
            let (width, height) = slot.handler.smallest(window)?;
            // SAFETY: with this message Windows passes a pointer to a
            // structure it owns for the length of the call.
            let limits = unsafe { (lparam.0 as *mut MINMAXINFO).as_mut() }?;
            limits.ptMinTrackSize.x = width;
            limits.ptMinTrackSize.y = height;
            Some(0)
        }
        // SAFETY: the caller vouches for the parameters.
        WM_NCCALCSIZE => unsafe { outline::measure(hwnd, wparam, lparam) },
        WM_NCHITTEST => {
            // SAFETY: the arguments are passed on as Windows gave them.
            let found = unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
            if found.0 != HTCLIENT as isize {
                // One of the edges that Windows kept.
                return Some(found.0);
            }
            let at = calls::to_inside(window, event::point(lparam.0));
            Some(slot.handler.part(window, at).code() as isize)
        }
        WM_NCRBUTTONUP if wparam.0 == HTCAPTION as usize => {
            menu::show(window, event::point(lparam.0));
            Some(0)
        }
        WM_SYSCOMMAND if menu::is_for_a_menu_bar(wparam.0, lparam.0) => Some(0),
        _ => None,
    }
}
