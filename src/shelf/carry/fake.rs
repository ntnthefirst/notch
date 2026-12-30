//! Drags that end at once, for tests and for the test profile. The mouse
//! is not touched.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use super::{Carry, DragEnd, Held};

struct State {
    end: DragEnd,
    carried: Vec<Vec<PathBuf>>,
    said: Vec<String>,
}

/// A handle to the fake. Clones share one record, so a test keeps one
/// while the code under test owns the other. Every drag is called off
/// until the script says otherwise.
#[derive(Clone)]
pub struct FakeCarry {
    state: Rc<RefCell<State>>,
}

impl Default for FakeCarry {
    fn default() -> Self {
        Self {
            state: Rc::new(RefCell::new(State {
                end: DragEnd::Cancelled,
                carried: Vec::new(),
                said: Vec::new(),
            })),
        }
    }
}

impl FakeCarry {
    pub fn new() -> Self {
        Self::default()
    }

    /// How every drag ends from now on.
    pub fn end_with(&self, end: DragEnd) {
        self.state.borrow_mut().end = end;
    }

    /// The text of every drag of a text, in order.
    pub fn said(&self) -> Vec<String> {
        self.state.borrow().said.clone()
    }

    /// The files of every drag, in order.
    pub fn carried(&self) -> Vec<Vec<PathBuf>> {
        self.state.borrow().carried.clone()
    }
}

impl Carry for FakeCarry {
    fn carry(&self, files: &[PathBuf], _held: Option<Held<'_>>) -> DragEnd {
        let mut state = self.state.borrow_mut();
        state.carried.push(files.to_vec());
        state.end
    }

    fn carry_text(&self, text: &str) -> DragEnd {
        let mut state = self.state.borrow_mut();
        state.said.push(text.to_owned());
        state.end
    }
}
