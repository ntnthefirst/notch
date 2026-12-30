//! A notification area that exists only in memory, for tests and for the
//! test profile. Nothing it does reaches the taskbar.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Anchor, Command, Look, Menu, Taskbar, Tray, Unavailable};

/// One request to the notification area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Add(Look),
    Update(Look),
    Remove,
    Choose(Menu, Anchor),
}

struct State {
    taskbar: Taskbar,
    icon: Option<Look>,
    refusals: u32,
    pick: Option<Command>,
    while_open: Option<Box<dyn FnMut()>>,
    calls: Vec<Call>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            taskbar: Taskbar::Dark,
            icon: None,
            refusals: 0,
            pick: None,
            while_open: None,
            calls: Vec::new(),
        }
    }
}

/// A handle to the fake. Clones share one notification area, so a test
/// keeps one while the code under test owns the other.
#[derive(Clone, Default)]
pub struct FakeTray {
    state: Rc<RefCell<State>>,
}

impl FakeTray {
    pub fn new() -> Self {
        Self::default()
    }

    /// What the taskbar looks like from now on.
    pub fn set_taskbar(&self, taskbar: Taskbar) {
        self.state.borrow_mut().taskbar = taskbar;
    }

    /// Makes the next `count` attempts to add the icon fail, as when the
    /// taskbar is not there yet.
    pub fn refuse_next(&self, count: u32) {
        self.state.borrow_mut().refusals = count;
    }

    /// Loses the icon without a word, as a restart of Explorer does.
    pub fn forget(&self) {
        self.state.borrow_mut().icon = None;
    }

    /// What the user picks from every menu from now on; `None` dismisses
    /// the menu.
    pub fn pick(&self, command: Option<Command>) {
        self.state.borrow_mut().pick = command;
    }

    /// Something that happens while the menu is open, each time.
    pub fn while_open(&self, happening: impl FnMut() + 'static) {
        self.state.borrow_mut().while_open = Some(Box::new(happening));
    }

    /// The icon as it is in the notification area, if it is there.
    pub fn icon(&self) -> Option<Look> {
        self.state.borrow().icon
    }

    /// Every request so far, oldest first.
    pub fn calls(&self) -> Vec<Call> {
        self.state.borrow().calls.clone()
    }
}

impl Tray for FakeTray {
    fn taskbar(&self) -> Taskbar {
        self.state.borrow().taskbar
    }

    fn add(&mut self, look: &Look) -> Result<(), Unavailable> {
        let mut state = self.state.borrow_mut();
        state.calls.push(Call::Add(*look));
        if state.refusals > 0 {
            state.refusals -= 1;
            return Err(Unavailable);
        }
        state.icon = Some(*look);
        Ok(())
    }

    fn update(&mut self, look: &Look) -> Result<(), Unavailable> {
        let mut state = self.state.borrow_mut();
        state.calls.push(Call::Update(*look));
        if state.icon.is_none() {
            return Err(Unavailable);
        }
        state.icon = Some(*look);
        Ok(())
    }

    fn remove(&mut self) {
        let mut state = self.state.borrow_mut();
        state.calls.push(Call::Remove);
        state.icon = None;
    }

    fn choose(&mut self, menu: &Menu, at: Anchor) -> Option<Command> {
        let happening = {
            let mut state = self.state.borrow_mut();
            state.calls.push(Call::Choose(menu.clone(), at));
            state.while_open.take()
        };
        // Called with the state free: what happens may ask the fake things.
        if let Some(mut happening) = happening {
            happening();
            self.state.borrow_mut().while_open.get_or_insert(happening);
        }
        self.state.borrow().pick
    }
}
