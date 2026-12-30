//! A top-level window: its class, the object that answers its messages, and
//! the loop that delivers them.

use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GWLP_USERDATA,
    GetMessageW, GetWindowLongPtrW, HMENU, HWND_TOPMOST, IDC_ARROW, IsWindowVisible, KillTimer,
    LoadCursorW, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
    UnregisterClassW, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_NCDESTROY, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{Error, HSTRING, PCWSTR, Result};

use super::message::decode;
pub use super::message::{Axis, Button, Compose, Message, PointerEvent, Touch};
use super::px::PxRect;

/// What a window procedure answers to the questions Windows asks it.
pub mod reply {
    use windows::Win32::UI::WindowsAndMessaging::{HTCLIENT, HTTRANSPARENT, MA_NOACTIVATE};

    /// To a hit test: this point is on the window.
    pub const ON_THE_WINDOW: isize = HTCLIENT as isize;
    /// To a hit test: nothing of the window is here, ask what lies below.
    pub const NOTHING_HERE: isize = HTTRANSPARENT as isize;
    /// To a click that would make the window the active one: take the
    /// click and stay inactive.
    pub const DO_NOT_ACTIVATE: isize = MA_NOACTIVATE as isize;
}

/// Names a window. Plain data, so code that calls nothing in Windows can
/// keep it and pass it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(isize);

impl WindowId {
    /// The number Windows knows the window by.
    pub const fn raw(self) -> isize {
        self.0
    }

    /// The window Windows knows by this number.
    pub const fn from_raw(raw: isize) -> Self {
        Self(raw)
    }

    pub(super) fn of(hwnd: HWND) -> Option<Self> {
        (!hwnd.is_invalid()).then_some(Self(hwnd.0 as isize))
    }

    /// The window, for the Windows calls that take one.
    pub fn hwnd(self) -> HWND {
        HWND(self.0 as *mut c_void)
    }
}

/// Answers the messages of a window.
pub trait Handler {
    /// Takes one message. `None` leaves the answer to Windows.
    ///
    /// Windows can deliver a message while an earlier one is still being
    /// handled, when the handler calls something that sends one. The
    /// handler has to expect that.
    fn message(&self, window: WindowId, message: Message) -> Option<isize>;
}

/// A registered window class, unregistered again on drop.
pub struct Class {
    name: HSTRING,
    module: HINSTANCE,
}

impl Class {
    /// Registers a class with this name for windows of this process.
    pub fn register(name: &str) -> Result<Self> {
        // SAFETY: with no name the call returns the module of this process,
        // which stays loaded for as long as the process runs.
        let module: HINSTANCE = unsafe { GetModuleHandleW(PCWSTR::null()) }?.into();
        // SAFETY: with no module the call loads a cursor of Windows itself,
        // which the system owns and never frees.
        let cursor = unsafe { LoadCursorW(HINSTANCE::default(), IDC_ARROW) }?;
        let name = HSTRING::from(name);
        let description = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(trampoline),
            hInstance: module,
            hCursor: cursor,
            lpszClassName: PCWSTR(name.as_ptr()),
            ..Default::default()
        };
        // SAFETY: the description and the name it points to outlive the
        // call, and the window procedure is a function of this binary.
        if unsafe { RegisterClassExW(&description) } == 0 {
            return Err(Error::from_win32());
        }
        Ok(Self { name, module })
    }
}

impl Drop for Class {
    fn drop(&mut self) {
        // SAFETY: the class was registered by this value with this module.
        // Should a window of it still exist the call fails and changes
        // nothing.
        let _ = unsafe { UnregisterClassW(&self.name, self.module) };
    }
}

/// What the user data of a window points at.
struct Slot {
    handler: Rc<dyn Handler>,
    /// Cleared when Windows has destroyed the window by itself, after which
    /// its number may be given to another window.
    alive: Cell<bool>,
}

/// A window, destroyed on drop. It stays on the thread that created it.
pub struct Window {
    id: WindowId,
    slot: *mut Slot,
    // Declared last: a class can only go once its windows are gone.
    _class: Class,
}

impl Window {
    /// Creates a hidden window that floats above the others without ever
    /// becoming the active one: layered, so each pixel has its own opacity,
    /// topmost, and a tool window, which keeps it out of the taskbar and
    /// out of Alt+Tab.
    pub fn overlay(class: Class, handler: Rc<dyn Handler>) -> Result<Self> {
        let style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        Self::create(class, handler, style, HWND::default())
    }

    /// Creates a hidden window that Windows keeps directly above `owner`,
    /// a window of this thread, and destroys along with it. Like the
    /// overlay, but opaque: for what Windows itself draws in a window.
    pub fn above(class: Class, owner: WindowId, handler: Rc<dyn Handler>) -> Result<Self> {
        let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        Self::create(class, handler, style, owner.hwnd())
    }

    /// Creates a hidden window in a style of its own.
    pub(super) fn create(
        class: Class,
        handler: Rc<dyn Handler>,
        style: WINDOW_EX_STYLE,
        owner: HWND,
    ) -> Result<Self> {
        // SAFETY: the class is registered and its name outlives the call,
        // which checks the owner itself. The window has no title or menu,
        // and starts hidden.
        let hwnd = unsafe {
            CreateWindowExW(
                style,
                &class.name,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                owner,
                HMENU::default(),
                class.module,
                None,
            )
        }?;
        let slot = Box::into_raw(Box::new(Slot {
            handler,
            alive: Cell::new(true),
        }));
        // SAFETY: the window was created just above, on this thread. The
        // slot stays allocated until `drop` has taken it out of the window.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, slot as isize) };
        Ok(Self {
            id: WindowId(hwnd.0 as isize),
            slot,
            _class: class,
        })
    }

    pub fn id(&self) -> WindowId {
        self.id
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the slot was allocated in `create` and is freed only
        // here. While the window is alive its user data is cleared first,
        // so the messages that destroying it sends no longer reach the
        // slot. A window that Windows already destroyed is left alone: its
        // number may belong to another window by now.
        unsafe {
            if (*self.slot).alive.get() {
                SetWindowLongPtrW(self.id.hwnd(), GWLP_USERDATA, 0);
                let _ = DestroyWindow(self.id.hwnd());
            }
            drop(Box::from_raw(self.slot));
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
    // data is null until `Window::create` stores a pointer to a slot, and
    // that slot stays allocated until `Window::drop` has cleared the user
    // data again. Both happen on this thread.
    let slot = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Slot).as_ref() };
    let reply = slot.and_then(|slot| {
        if message == WM_NCDESTROY {
            slot.alive.set(false);
        }
        let message = decode(message, wparam.0, lparam.0);
        slot.handler.message(WindowId(hwnd.0 as isize), message)
    });
    match reply {
        Some(value) => LRESULT(value),
        // SAFETY: the arguments are passed on exactly as Windows gave them.
        None => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

/// Puts the window on screen without making it the active window.
pub fn show_without_activating(window: WindowId) {
    // SAFETY: the call checks the window itself; a window that is gone
    // makes it do nothing.
    let _ = unsafe { ShowWindow(window.hwnd(), SW_SHOWNOACTIVATE) };
}

pub fn hide(window: WindowId) {
    // SAFETY: as for showing.
    let _ = unsafe { ShowWindow(window.hwnd(), SW_HIDE) };
}

pub fn is_visible(window: WindowId) -> bool {
    // SAFETY: the call checks the window itself.
    unsafe { IsWindowVisible(window.hwnd()) }.as_bool()
}

/// Moves the window to `rect` and above every window that is not topmost,
/// without activating it.
pub fn place_on_top(window: WindowId, rect: PxRect) -> Result<()> {
    // SAFETY: the call checks the window itself and takes plain numbers.
    unsafe {
        SetWindowPos(
            window.hwnd(),
            HWND_TOPMOST,
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            SWP_NOACTIVATE,
        )
    }
}

/// Makes Windows send [`Message::Timer`] with this number every `ms`
/// milliseconds, until [`stop_timer`]. Starting a running timer again
/// replaces it.
pub fn start_timer(window: WindowId, timer: usize, ms: u32) -> Result<()> {
    // SAFETY: the call checks the window itself; without a callback the
    // timer arrives as a message.
    if unsafe { SetTimer(window.hwnd(), timer, ms, None) } == 0 {
        return Err(Error::from_win32());
    }
    Ok(())
}

pub fn stop_timer(window: WindowId, timer: usize) {
    // SAFETY: the call checks the window itself. Stopping a timer that
    // does not run fails without changing anything.
    let _ = unsafe { KillTimer(window.hwnd(), timer) };
}

/// Sends every pointer message to this window, wherever the pointer goes,
/// until [`release_pointer`] or until Windows takes the capture away.
pub fn capture_pointer(window: WindowId) {
    // SAFETY: the call checks the window itself.
    unsafe { SetCapture(window.hwnd()) };
}

pub fn release_pointer() {
    // SAFETY: the call has no preconditions; without a capture it does
    // nothing.
    let _ = unsafe { ReleaseCapture() };
}

/// Asks for one [`Message::PointerLeft`], when the pointer next leaves the
/// window. When it is not over the window at all, that is right away.
pub fn tell_when_pointer_leaves(window: WindowId) {
    let mut request = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: window.hwnd(),
        dwHoverTime: 0,
    };
    // SAFETY: the request outlives the call, which checks the window
    // itself.
    let _ = unsafe { TrackMouseEvent(&mut request) };
}

/// Queues [`Message::App`] with this number for the window. This also works
/// for a window of another process.
pub fn post(window: WindowId, number: u32, wparam: usize, lparam: isize) -> Result<()> {
    let message = WM_APP.saturating_add(number);
    // SAFETY: the call checks the window itself, and the parameters are
    // plain numbers that point at nothing.
    unsafe { PostMessageW(window.hwnd(), message, WPARAM(wparam), LPARAM(lparam)) }
}

/// Asks the window to close, as the system does when it shuts down.
pub fn ask_to_close(window: WindowId) -> Result<()> {
    // SAFETY: as for `post`.
    unsafe { PostMessageW(window.hwnd(), WM_CLOSE, WPARAM(0), LPARAM(0)) }
}

/// Destroys a window of the calling thread.
pub fn destroy(window: WindowId) {
    // SAFETY: the call checks the window itself and refuses a window of
    // another thread.
    let _ = unsafe { DestroyWindow(window.hwnd()) };
}

/// A window of this class on the desktop of the calling thread, if any.
pub fn find(class_name: &str) -> Option<WindowId> {
    let class = HSTRING::from(class_name);
    // SAFETY: the class name is a null-terminated string that outlives the
    // call, and a null title matches every window.
    let found = unsafe { FindWindowW(&class, PCWSTR::null()) }.ok()?;
    WindowId::of(found)
}

/// Makes [`run_loop`] on this thread return `code`.
pub fn quit_loop(code: i32) {
    // SAFETY: the call has no preconditions.
    unsafe { PostQuitMessage(code) };
}

/// Delivers the messages of this thread's windows until [`quit_loop`], and
/// returns its code.
pub fn run_loop() -> Result<i32> {
    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is valid for the write, and a null window means
        // every window of this thread.
        let got = unsafe { GetMessageW(&mut message, HWND::default(), 0, 0) };
        match got.0 {
            0 => return Ok(message.wParam.0 as i32),
            -1 => return Err(Error::from_win32()),
            _ => dispatch(&message),
        }
    }
}

fn dispatch(message: &MSG) {
    // SAFETY: the message was just filled in by Windows for this thread.
    unsafe {
        let _ = TranslateMessage(message);
        DispatchMessageW(message);
    }
}

/// Sends the window a message as Windows would, and waits for the answer.
/// Nothing when the message has no form that is safe to make up, as with
/// one that carries a handle or a pointer.
#[cfg(feature = "dev")]
pub fn send(window: WindowId, message: Message) -> Option<isize> {
    use windows::Win32::UI::WindowsAndMessaging::SendMessageW;

    let (number, wparam, lparam) = super::message::encode(message)?;
    // SAFETY: the call checks the window itself. `encode` only gives
    // messages whose parameters are plain numbers, so nothing on the
    // other side reads them as a pointer.
    let answer = unsafe { SendMessageW(window.hwnd(), number, WPARAM(wparam), LPARAM(lparam)) };
    Some(answer.0)
}

/// Delivers the messages that are waiting right now, without waiting for
/// more. Returns the code when one of them ended the loop.
#[cfg(feature = "dev")]
pub fn pump() -> Option<i32> {
    use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, WM_QUIT};

    let mut message = MSG::default();
    // SAFETY: as for `run_loop`.
    while unsafe { PeekMessageW(&mut message, HWND::default(), 0, 0, PM_REMOVE) }.as_bool() {
        if message.message == WM_QUIT {
            return Some(message.wParam.0 as i32);
        }
        dispatch(&message);
    }
    None
}
