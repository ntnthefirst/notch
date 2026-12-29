//! A screen that exists only in memory, for tests and for the test
//! profile. It listens to nothing and sees no window of the user.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Screen, Sources, UserState, Window, WindowId};

#[derive(Default)]
struct State {
    windows: Vec<Window>,
    foreground: Option<WindowId>,
    user: UserState,
    listening: bool,
    renewals: u32,
}

/// A handle to the fake. Clones share one screen, so a test keeps one
/// while the code under test owns the other.
#[derive(Clone, Default)]
pub struct FakeScreen {
    state: Rc<RefCell<State>>,
}

impl FakeScreen {
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens a window, or changes the one with the same id.
    pub fn put(&self, window: Window) {
        let mut state = self.state.borrow_mut();
        state.windows.retain(|other| other.id != window.id);
        state.windows.push(window);
    }

    /// Closes a window. When it was in front, nothing is in front now.
    pub fn close(&self, id: WindowId) {
        let mut state = self.state.borrow_mut();
        state.windows.retain(|window| window.id != id);
        if state.foreground == Some(id) {
            state.foreground = None;
        }
    }

    /// Brings a window to the front; `None` leaves nothing in front.
    pub fn bring_forward(&self, id: Option<WindowId>) {
        self.state.borrow_mut().foreground = id;
    }

    pub fn set_user_state(&self, user: UserState) {
        self.state.borrow_mut().user = user;
    }

    /// Whether the watcher asked for the notices of Windows.
    pub fn is_listening(&self) -> bool {
        self.state.borrow().listening
    }

    /// How often the shell was asked again.
    pub fn renewals(&self) -> u32 {
        self.state.borrow().renewals
    }
}

impl Screen for FakeScreen {
    fn listen(&mut self) -> Sources {
        self.state.borrow_mut().listening = true;
        Sources {
            foreground: true,
            shell: true,
        }
    }

    fn renew(&mut self) -> Sources {
        self.state.borrow_mut().renewals += 1;
        Sources {
            foreground: true,
            shell: true,
        }
    }

    fn foreground(&self) -> Option<Window> {
        self.state
            .borrow()
            .foreground
            .and_then(|id| self.window(id))
    }

    fn window(&self, id: WindowId) -> Option<Window> {
        let state = self.state.borrow();
        state.windows.iter().find(|window| window.id == id).copied()
    }

    fn user_state(&self) -> UserState {
        self.state.borrow().user
    }
}
