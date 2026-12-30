//! A window that shows a page to a screen reader. It is of the kind the
//! panel is: layered, above others and never active.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle, ThreadId};

use notch::accessibility::{Request, Tree};
use notch::dev::guard;
use notch::platform::automation::Host;
use notch::platform::window::{self, WindowId};
use notch::profile::Profile;
use notch::reveal::Target;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetWindowRect, PostThreadMessageW, RegisterClassW, WM_APP,
    WM_DESTROY, WM_GETOBJECT, WM_QUIT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::HSTRING;

use crate::page::{Page, SCALE, SIZE};

/// Messages of the app, counted from the first one it may use.
const WAKE: u32 = 0;
/// Shows the panel, or hides it when the first parameter is zero.
const SHOW: u32 = 1;

/// Where the window lies, in pixels.
const PLACE: (i32, i32) = (200, 40);

thread_local! {
    static PANEL: RefCell<Option<Rc<Panel>>> = const { RefCell::new(None) };
}

/// What the client can see of the panel besides asking UI Automation.
#[derive(Default)]
pub struct Log {
    /// What the window was asked, in that order.
    pub requests: Vec<Request>,
    /// The threads that calls of the client arrived on.
    pub callers: Vec<ThreadId>,
    /// The nodes of the latest tree: how deep each lies, and its name.
    pub outline: Vec<(usize, String)>,
    /// How many frames the panel has drawn.
    pub frames: usize,
    /// The window is gone.
    pub is_closed: bool,
}

/// A panel that runs on a thread of its own.
pub struct Running {
    pub window: WindowId,
    pub log: Arc<Mutex<Log>>,
    thread: JoinHandle<()>,
    /// What Windows knows the thread by.
    number: u32,
}

impl Running {
    pub fn thread(&self) -> ThreadId {
        self.thread.thread().id()
    }

    pub fn show(&self, shown: bool) {
        window::post(self.window, SHOW, usize::from(shown), 0).unwrap();
    }

    /// Closes the window. Its thread goes on, as the app can after its
    /// window is gone.
    pub fn close(&self) {
        window::ask_to_close(self.window).unwrap();
    }

    pub fn end(self) {
        // SAFETY: the thread was made here and still runs, so the number is
        // that of no other thread.
        unsafe { PostThreadMessageW(self.number, WM_QUIT, WPARAM(0), LPARAM(0)) }.unwrap();
        self.thread.join().unwrap();
    }
}

/// Makes the window, hidden, and lets it run.
pub fn start() -> Running {
    let log = Arc::new(Mutex::new(Log::default()));
    let (ready, window) = mpsc::channel();
    let thread = thread::spawn({
        let log = Arc::clone(&log);
        move || run(&ready, &log)
    });
    let (window, number) = window.recv().unwrap();
    Running {
        window,
        log,
        thread,
        number,
    }
}

fn run(ready: &Sender<(WindowId, u32)>, log: &Arc<Mutex<Log>>) {
    // Nothing in this test may make a window anywhere but out of sight.
    guard::check(false).unwrap();
    let window = make_window();
    let host = Host::attach(window, {
        let log = Arc::clone(log);
        move || {
            log.lock().unwrap().callers.push(thread::current().id());
            window::post(window, WAKE, 0, 0).unwrap();
        }
    });
    let panel = Rc::new(Panel {
        host: host.unwrap(),
        page: RefCell::new(Page::new()),
        window,
        log: Arc::clone(log),
        built_unheard: Cell::new(false),
    });
    PANEL.set(Some(Rc::clone(&panel)));
    // SAFETY: the call has no preconditions.
    ready
        .send((window, unsafe { GetCurrentThreadId() }))
        .unwrap();
    window::run_loop().unwrap();
    assert!(!panel.built_unheard.get());
    // Nobody holds on to an object of a window that is gone, and the host
    // goes while its thread still runs.
    PANEL.take();
    assert_eq!(Rc::strong_count(&panel), 1);
}

fn make_window() -> WindowId {
    let profile = Profile::test(std::path::Path::new("accessibility"));
    let class = HSTRING::from(profile.window_class());
    let description = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        lpszClassName: windows::core::PCWSTR(class.as_ptr()),
        ..Default::default()
    };
    // SAFETY: the description and the name of the class live until both
    // calls return, and the procedure is there as long as the process. The
    // window has no parent, menu or title, and starts hidden.
    let window = unsafe {
        assert_ne!(RegisterClassW(&description), 0);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            &class,
            None,
            WS_POPUP,
            PLACE.0,
            PLACE.1,
            (SIZE.width * SCALE) as i32,
            (SIZE.height * SCALE) as i32,
            None,
            None,
            None,
            None,
        )
    };
    WindowId::from_raw(window.unwrap().0 as isize)
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // The panel is copied out: a message can arrive during another one.
    let panel = PANEL.with_borrow(Clone::clone);
    let reply = panel.and_then(|panel| panel.message(message, wparam.0, lparam.0));
    match reply {
        Some(value) => LRESULT(value),
        // SAFETY: the parameters are passed on as Windows gave them.
        None => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

struct Panel {
    host: Host,
    page: RefCell<Page>,
    window: WindowId,
    log: Arc<Mutex<Log>>,
    /// A tree was made while nobody was there to read it.
    built_unheard: Cell<bool>,
}

impl Panel {
    /// What the window of the app does with a message.
    fn message(&self, message: u32, wparam: usize, lparam: isize) -> Option<isize> {
        const WAKING: u32 = WM_APP + WAKE;
        const SHOWING: u32 = WM_APP + SHOW;
        match message {
            WM_GETOBJECT => self.host.answer(wparam, lparam, || self.tree()),
            WAKING => {
                for request in self.host.requests() {
                    self.log.lock().unwrap().requests.push(request.clone());
                    let words = self.page.borrow_mut().carry_out(request);
                    if let Some(words) = words {
                        self.host.announce(words);
                    }
                }
                self.draw();
                Some(0)
            }
            SHOWING => {
                self.show(wparam != 0);
                Some(0)
            }
            WM_DESTROY => {
                self.host.detach();
                self.log.lock().unwrap().is_closed = true;
                Some(0)
            }
            _ => None,
        }
    }

    fn show(&self, shown: bool) {
        self.page.borrow_mut().shown = if shown { Target::Open } else { Target::Hidden };
        if shown {
            window::show_without_activating(self.window);
        } else {
            window::hide(self.window);
        }
        self.draw();
    }

    fn draw(&self) {
        self.page.borrow_mut().draw();
        let heard = self.host.is_heard();
        self.host.drawn(|| {
            self.built_unheard.set(self.built_unheard.get() || !heard);
            self.tree()
        });
        self.log.lock().unwrap().frames += 1;
    }

    fn tree(&self) -> Tree {
        let mut rect = RECT::default();
        // SAFETY: the window is there and `rect` is valid for the write.
        unsafe { GetWindowRect(self.window.hwnd(), &mut rect) }.unwrap();
        let tree = self.page.borrow().tree((rect.left, rect.top));
        self.log.lock().unwrap().outline = outline(&tree);
        tree
    }
}

fn outline(tree: &Tree) -> Vec<(usize, String)> {
    fn add(tree: &Tree, places: &[usize], depth: usize, out: &mut Vec<(usize, String)>) {
        for node in places.iter().filter_map(|&at| tree.get(at)) {
            out.push((depth, node.name.clone()));
            add(tree, &node.children, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    add(tree, tree.top(), 1, &mut out);
    out
}
