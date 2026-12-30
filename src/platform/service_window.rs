//! One hidden window for everything Windows tells the app.
//!
//! A global shortcut, a click on the tray icon, a change of theme or
//! display, the restart of Explorer: Windows reports each of them by sending
//! a message to a window. This is that window. It is created once, is never
//! shown, and lives as long as the app, whatever the panel does.
//!
//! It is a real top-level window and not a message-only one, because
//! broadcasts such as `TaskbarCreated` only reach top-level windows.
//!
//! Features subscribe to the messages they care about and are called on the
//! thread that owns the window, while it handles its messages. The window
//! always gives Windows the default answer: handlers listen, they do not
//! reply.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, HMENU,
    KillTimer, PostMessageW, RegisterClassW, RegisterWindowMessageW, SetTimer, SetWindowLongPtrW,
    UnregisterClassW, WM_CLOSE, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{Error, HSTRING, PCWSTR, Result};

/// The messages features subscribe to: those of Windows under the names
/// used here, and the app's own. Each of the app's own has one meaning, so
/// two features can never mistake each other's messages.
pub mod message {
    use windows::Win32::UI::WindowsAndMessaging::WM_APP;

    /// The clipboard changed. Arrives once the clipboard port is
    /// subscribed.
    pub use windows::Win32::UI::WindowsAndMessaging::WM_CLIPBOARDUPDATE as CLIPBOARD_CHANGE;
    /// Something asks the window to close. The window stays; whoever
    /// subscribes ends the app in order.
    pub use windows::Win32::UI::WindowsAndMessaging::WM_CLOSE as CLOSE;
    /// The monitors changed: one came or went, or changed its size.
    pub use windows::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE as DISPLAY_CHANGE;
    /// Windows is signing the user out or shutting down. The first value
    /// is not zero when it goes on; the process can be gone as soon as the
    /// window has answered.
    pub use windows::Win32::UI::WindowsAndMessaging::WM_ENDSESSION as END_SESSION;
    /// A global shortcut was pressed. The first value is the number it
    /// was registered under.
    pub use windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY as HOTKEY;
    /// Windows has news about power: the plug, the battery, battery
    /// saver, going to sleep or waking up. The first value says which.
    pub use windows::Win32::UI::WindowsAndMessaging::WM_POWERBROADCAST as POWER;
    /// A setting of Windows changed, such as the theme of the taskbar.
    pub use windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE as SETTING_CHANGE;
    /// The clock of Windows was set, or its time zone changed.
    pub use windows::Win32::UI::WindowsAndMessaging::WM_TIMECHANGE as TIME_CHANGE;
    /// A timer of the window went off. The first value is its number.
    pub use windows::Win32::UI::WindowsAndMessaging::WM_TIMER as TIMER;
    /// The session of the user was locked, or moved to the screen of
    /// another PC. Arrives while there is a registration of
    /// [`session`](crate::platform::session). The first value says which.
    pub use windows::Win32::UI::WindowsAndMessaging::WM_WTSSESSION_CHANGE as SESSION_CHANGE;

    /// The shell reports a click or a key press on the tray icon.
    pub const TRAY: u32 = WM_APP + 1;
    /// The shell reports to the app bar registration, among other things
    /// that a full-screen app opened or closed.
    pub const APP_BAR: u32 = WM_APP + 2;
    /// Another window came to the front.
    pub const FOREGROUND: u32 = WM_APP + 3;
    /// A helper process sent a request, which waits to be answered.
    pub const REQUESTS: u32 = WM_APP + 4;
    /// A worker of a part of the app has news. The first value is the
    /// number of the part.
    pub const PARTS: u32 = WM_APP + 5;
}

/// The timers of the service window. A timer arrives as `WM_TIMER` with its
/// number as the first value.
pub mod timer {
    /// Time to try again to put the icon in the notification area.
    pub const TRAY_RETRY: usize = 1;
    /// Time to look again at a clipboard that another program held open.
    pub const CLIPBOARD_RETRY: usize = 2;
    /// The files of a selection that came from outside are all there.
    pub const HANDOVER: usize = 3;
    /// The earliest moment at which a part of the app has something to do.
    pub const PARTS: usize = 4;
}

/// What Explorer broadcasts when it has made a new taskbar, at sign-in and
/// after it was restarted. Everything registered with the old taskbar is
/// gone by then.
const TASKBAR_CREATED: &str = "TaskbarCreated";

/// The number Windows gives to the message with this name, the same in
/// every process for as long as the session lasts.
pub fn registered_message(name: &str) -> Result<u32> {
    let name = HSTRING::from(name);
    // SAFETY: `name` is a null-terminated string that outlives the call.
    match unsafe { RegisterWindowMessageW(&name) } {
        0 => Err(Error::from_win32()),
        number => Ok(number),
    }
}

/// The number of the message that announces a new taskbar.
pub fn taskbar_created() -> Result<u32> {
    registered_message(TASKBAR_CREATED)
}

/// The two values that come with a message. What they mean depends on the
/// message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub wparam: usize,
    pub lparam: isize,
}

/// Wakes the service window from another thread: all it can do is queue
/// one message, which is always the same. Once the window is gone it does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waker {
    // The number of the window. A number may cross threads, and queueing
    // a message is something Windows allows from any of them.
    window: isize,
    message: u32,
    value: usize,
}

impl Waker {
    pub fn wake(self) {
        let window = HWND(self.window as *mut std::ffi::c_void);
        // SAFETY: the call takes plain values and works from any thread;
        // a window that no longer exists makes it fail, which is fine.
        let _ = unsafe { PostMessageW(window, self.message, WPARAM(self.value), LPARAM(0)) };
    }
}

type Handler = Rc<RefCell<dyn FnMut(Message)>>;

struct Route {
    id: u64,
    message: u32,
    handler: Handler,
}

#[derive(Default)]
struct Routes {
    routes: RefCell<Vec<Route>>,
    issued: Cell<u64>,
}

impl Routes {
    fn add(&self, message: u32, handler: Handler) -> u64 {
        let id = self.issued.get() + 1;
        self.issued.set(id);
        self.routes.borrow_mut().push(Route {
            id,
            message,
            handler,
        });
        id
    }

    fn remove(&self, id: u64) {
        let removed = {
            let mut routes = self.routes.borrow_mut();
            let at = routes.iter().position(|route| route.id == id);
            at.map(|at| routes.remove(at))
        };
        // Dropped only now: what the handler owns may hold a subscription
        // of its own, which comes back here when it goes.
        drop(removed);
    }

    fn dispatch(&self, message: u32, values: Message) {
        // Copied out first: a handler may subscribe or unsubscribe.
        let handlers: Vec<Handler> = self
            .routes
            .borrow()
            .iter()
            .filter(|route| route.message == message)
            .map(|route| Rc::clone(&route.handler))
            .collect();
        for handler in handlers {
            // Windows delivers messages while a handler has a menu open or
            // sends a message itself. A handler that is still at work is
            // not entered a second time.
            if let Ok(mut handler) = handler.try_borrow_mut() {
                handler(values);
            }
        }
    }
}

/// Keeps a handler subscribed. Dropping it ends the subscription.
#[must_use = "dropping a subscription ends it at once"]
pub struct Subscription {
    routes: Weak<Routes>,
    id: u64,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(routes) = self.routes.upgrade() {
            routes.remove(self.id);
        }
    }
}

/// A way to reach the service window for code that cannot borrow it, such
/// as a handler it calls. Once the window is gone its calls fail and do
/// nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle(HWND);

impl Handle {
    /// The window, for the Windows calls that take one.
    pub fn raw(self) -> HWND {
        self.0
    }

    /// Queues a message for the window. It is handled when the thread of
    /// the window next handles its messages.
    pub fn post(self, message: u32, values: Message) -> Result<()> {
        // SAFETY: the call takes plain values; a window that no longer
        // exists makes it fail.
        unsafe {
            PostMessageW(
                self.0,
                message,
                WPARAM(values.wparam),
                LPARAM(values.lparam),
            )
        }
    }

    /// A way to say `message` to the window from any thread.
    pub fn waker(self, message: u32) -> Waker {
        self.waker_with(message, 0)
    }

    /// The same, with `value` as the first value of the message.
    pub fn waker_with(self, message: u32, value: usize) -> Waker {
        Waker {
            window: self.0.0 as isize,
            message,
            value,
        }
    }

    /// Asks for `WM_TIMER` with this timer number every `every_ms`, until
    /// the timer is stopped. Starting a running timer starts it afresh.
    pub fn start_timer(self, timer: usize, every_ms: u32) -> Result<()> {
        // SAFETY: the call takes plain values; without a callback the
        // timer arrives as a message to the window.
        match unsafe { SetTimer(self.0, timer, every_ms, None) } {
            0 => Err(Error::from_win32()),
            _ => Ok(()),
        }
    }

    /// Stops a timer. Stopping one that does not run is fine.
    pub fn stop_timer(self, timer: usize) {
        // SAFETY: the call takes plain values. It only fails when there is
        // no such timer, which is the state asked for.
        let _ = unsafe { KillTimer(self.0, timer) };
    }
}

/// The hidden window. It stays on the thread that created it, and that
/// thread has to handle its messages.
pub struct ServiceWindow {
    window: HWND,
    class: HSTRING,
    module: HINSTANCE,
    routes: Rc<Routes>,
}

impl ServiceWindow {
    /// The class name of the service window that goes with a panel of the
    /// given class, so two profiles never share one.
    pub fn class_for(panel_class: &str) -> String {
        format!("{panel_class}.Service")
    }

    /// Creates the window. It is not shown, now or later.
    pub fn create(class_name: &str) -> Result<Self> {
        let class = HSTRING::from(class_name);
        // SAFETY: with no name the call returns the module of this
        // process, which stays loaded.
        let module: HINSTANCE = unsafe { GetModuleHandleW(PCWSTR::null()) }?.into();
        let description = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: module,
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        // SAFETY: the description and the class name it points to outlive
        // the call, and the window procedure is a function of this binary.
        if unsafe { RegisterClassW(&description) } == 0 {
            return Err(Error::from_win32());
        }
        let window = match create_hidden(&class, module) {
            Ok(window) => window,
            Err(error) => {
                // SAFETY: the class was registered just above and no
                // window uses it.
                let _ = unsafe { UnregisterClassW(&class, module) };
                return Err(error);
            }
        };
        let routes = Rc::new(Routes::default());
        // SAFETY: the window was just created by this thread. The pointer
        // stays valid for as long as the window exists: `routes` is kept
        // in the value returned here, which destroys the window first.
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Rc::as_ptr(&routes) as isize) };
        Ok(Self {
            window,
            class,
            module,
            routes,
        })
    }

    pub fn handle(&self) -> Handle {
        Handle(self.window)
    }

    /// Calls `handler` for every `message` the window gets from now on,
    /// until the subscription is dropped. Handlers of one message run in
    /// the order they subscribed.
    pub fn subscribe(&self, message: u32, handler: impl FnMut(Message) + 'static) -> Subscription {
        let id = self.routes.add(message, Rc::new(RefCell::new(handler)));
        Subscription {
            routes: Rc::downgrade(&self.routes),
            id,
        }
    }
}

impl Drop for ServiceWindow {
    fn drop(&mut self) {
        // SAFETY: the window and its class were created by this value, on
        // this thread, and are not used after this. The routes are still
        // alive while the window handles its last messages.
        unsafe {
            let _ = DestroyWindow(self.window);
            let _ = UnregisterClassW(&self.class, self.module);
        }
    }
}

fn create_hidden(class: &HSTRING, module: HINSTANCE) -> Result<HWND> {
    // SAFETY: the class is registered. The window has no parent and no
    // menu, and without WS_VISIBLE it is created hidden. As a tool window
    // that cannot be activated it stays out of the taskbar and Alt+Tab
    // even if something should ever show it.
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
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
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: reading the user data of a window has no preconditions. It
    // is zero until `create` has stored the pointer.
    let routes = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const Routes;
    // SAFETY: the pointer is null or the one `create` stored. The
    // `ServiceWindow` keeps those routes alive and destroys the window, on
    // this thread, before it lets go of them.
    if let Some(routes) = unsafe { routes.as_ref() } {
        let values = Message {
            wparam: wparam.0,
            lparam: lparam.0,
        };
        routes.dispatch(message, values);
    }
    if message == WM_CLOSE {
        // The default answer would destroy the window under the features
        // that use it. Whoever wants the app to close on this subscribes
        // to the message and ends the app in order.
        return LRESULT(0);
    }
    // SAFETY: the arguments are passed on exactly as Windows gave them.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests;
