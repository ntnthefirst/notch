//! Live pictures that nobody sees: which window shows, and where, is
//! kept for the test to look at.

use std::cell::RefCell;
use std::rc::Rc;

use super::{LiveView, NotShown, PanelId, Placed, PxSize, WindowId};

#[derive(Default)]
struct State {
    /// The windows there are to show.
    windows: Vec<(WindowId, PxSize)>,
    source: Option<WindowId>,
    shown: Option<Placed>,
    failure: Option<NotShown>,
    second: Option<FakeLiveView>,
}

#[derive(Clone, Default)]
pub struct FakeLiveView {
    state: Rc<RefCell<State>>,
}

impl FakeLiveView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens a window that can be shown, or gives it another size.
    pub fn put_window(&self, id: WindowId, size: PxSize) {
        let mut state = self.state.borrow_mut();
        state.windows.retain(|(known, _)| *known != id);
        state.windows.push((id, size));
    }

    /// Makes everything but closing fail, until told otherwise.
    pub fn fail_with(&self, failure: Option<NotShown>) {
        self.state.borrow_mut().failure = failure;
    }

    /// The window the picture is of.
    pub fn source(&self) -> Option<WindowId> {
        self.state.borrow().source
    }

    /// What shows and where; `None` while nothing does.
    pub fn shown(&self) -> Option<Placed> {
        self.state.borrow().shown
    }

    /// The one [`LiveView::another`] hands out.
    pub fn second(&self) -> Self {
        let mut state = self.state.borrow_mut();
        state.second.get_or_insert_with(Self::new).clone()
    }

    fn check(&self) -> Result<PxSize, NotShown> {
        let state = self.state.borrow();
        if let Some(failure) = state.failure {
            return Err(failure);
        }
        let mut windows = state.windows.iter();
        let found = windows.find(|(id, _)| Some(*id) == state.source);
        found.map(|(_, size)| *size).ok_or(NotShown::Gone)
    }
}

impl LiveView for FakeLiveView {
    fn open(&mut self, _: PanelId, source: WindowId) -> Result<PxSize, NotShown> {
        self.close();
        self.state.borrow_mut().source = Some(source);
        self.check().inspect_err(|_| self.close())
    }

    fn size(&self) -> Result<PxSize, NotShown> {
        self.check()
    }

    fn place(&mut self, placed: Option<Placed>) -> Result<(), NotShown> {
        // Hiding always works, also when the window is gone.
        if placed.is_some() {
            self.check()?;
        }
        self.state.borrow_mut().shown = placed;
        Ok(())
    }

    fn another(&self) -> Box<dyn LiveView> {
        Box::new(self.second())
    }

    fn close(&mut self) {
        let mut state = self.state.borrow_mut();
        state.source = None;
        state.shown = None;
    }
}
