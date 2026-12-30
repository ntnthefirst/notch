//! Calls and windows that exist only in memory, for tests and for the
//! test profile.

use std::cell::RefCell;
use std::rc::Rc;

use super::{NotRaised, Notify, OpenWindow, Port, Unread, Usage, WindowId};

struct State {
    usage: Result<Vec<Usage>, Unread>,
    windows: Vec<OpenWindow>,
    /// Windows will not bring anything in front.
    refuses: bool,
    raised: Vec<WindowId>,
    listener: Option<Rc<RefCell<Notify>>>,
}

/// A handle to the fake. Clones share one desktop, so a test keeps one
/// while the code under test owns the other. It starts without a call and
/// without a window.
#[derive(Clone)]
pub struct FakeCalls {
    state: Rc<RefCell<State>>,
}

impl Default for FakeCalls {
    fn default() -> Self {
        Self {
            state: Rc::new(RefCell::new(State {
                usage: Ok(Vec::new()),
                windows: Vec::new(),
                refuses: false,
                raised: Vec::new(),
                listener: None,
            })),
        }
    }
}

impl FakeCalls {
    pub fn new() -> Self {
        Self::default()
    }

    /// The records of use from now on, or why they cannot be read. Told
    /// to whoever watches, on this thread.
    pub fn put_usage(&self, usage: Result<Vec<Usage>, Unread>) {
        self.state.borrow_mut().usage = usage;
        // Let go of the state first: whoever is told will read again.
        let listener = self.state.borrow().listener.clone();
        if let Some(listener) = listener {
            (*listener.borrow_mut())();
        }
    }

    /// The open windows, front to back.
    pub fn put_windows(&self, windows: Vec<OpenWindow>) {
        self.state.borrow_mut().windows = windows;
    }

    /// Whether Windows keeps every window where it is.
    pub fn refuse(&self, refuses: bool) {
        self.state.borrow_mut().refuses = refuses;
    }

    /// The windows that were brought in front, in order.
    pub fn raised(&self) -> Vec<WindowId> {
        self.state.borrow().raised.clone()
    }

    pub fn is_watched(&self) -> bool {
        self.state.borrow().listener.is_some()
    }
}

impl Port for FakeCalls {
    fn usage(&self) -> Result<Vec<Usage>, Unread> {
        self.state.borrow().usage.clone()
    }

    fn watch(&mut self, notify: Notify) -> Result<(), Unread> {
        self.stop();
        self.usage()?;
        self.state.borrow_mut().listener = Some(Rc::new(RefCell::new(notify)));
        Ok(())
    }

    fn stop(&mut self) {
        self.state.borrow_mut().listener = None;
    }

    fn windows(&self) -> Vec<OpenWindow> {
        self.state.borrow().windows.clone()
    }

    fn bring_to_front(&self, window: WindowId) -> Result<(), NotRaised> {
        let mut state = self.state.borrow_mut();
        if !state.windows.iter().any(|open| open.id == window) {
            return Err(NotRaised::Gone);
        }
        if state.refuses {
            return Err(NotRaised::Refused);
        }
        state.raised.push(window);
        Ok(())
    }
}
