//! A table that lives in memory, for tests and for the test profile.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Action, Hotkeys, Refusal};
use crate::settings::shortcut::Shortcut;

/// One call that reached the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Register(Action, Shortcut),
    Unregister(Action),
}

#[derive(Default)]
struct State {
    registered: Vec<(Action, Shortcut)>,
    taken: Vec<Shortcut>,
    refusing_with: Option<u32>,
    calls: Vec<Call>,
}

/// Stands in for the shortcut table of Windows. Clones share one table, so
/// a test can keep one clone to look at while the code under test owns the
/// other. Like Windows, it refuses a combination that is already held.
#[derive(Clone, Default)]
pub struct FakeHotkeys {
    state: Rc<RefCell<State>>,
}

impl FakeHotkeys {
    /// An empty table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets another program hold this combination from now on.
    pub fn take(&self, shortcut: Shortcut) {
        self.state.borrow_mut().taken.push(shortcut);
    }

    /// Ends what [`FakeHotkeys::take`] started: the other program let go.
    pub fn free(&self, shortcut: Shortcut) {
        self.state
            .borrow_mut()
            .taken
            .retain(|held| *held != shortcut);
    }

    /// Makes every registration fail with this Windows error code from now
    /// on, or work again with `None`.
    pub fn refuse_with(&self, code: Option<u32>) {
        self.state.borrow_mut().refusing_with = code;
    }

    /// What the app holds now, in the order it was registered.
    pub fn registered(&self) -> Vec<(Action, Shortcut)> {
        self.state.borrow().registered.clone()
    }

    /// Every call so far, oldest first.
    pub fn calls(&self) -> Vec<Call> {
        self.state.borrow().calls.clone()
    }
}

impl Hotkeys for FakeHotkeys {
    fn register(&mut self, action: Action, shortcut: Shortcut) -> Result<(), Refusal> {
        let mut state = self.state.borrow_mut();
        state.calls.push(Call::Register(action, shortcut));
        if let Some(code) = state.refusing_with {
            return Err(Refusal::Other(code));
        }
        let held_here = state.registered.iter().any(|(_, held)| *held == shortcut);
        if held_here || state.taken.contains(&shortcut) {
            return Err(Refusal::Taken);
        }
        state.registered.push((action, shortcut));
        Ok(())
    }

    fn unregister(&mut self, action: Action) {
        let mut state = self.state.borrow_mut();
        state.calls.push(Call::Unregister(action));
        state.registered.retain(|(held_by, _)| *held_by != action);
    }
}
