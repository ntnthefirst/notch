//! Meters that show what a script says, for tests and for the test
//! profile.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Meters, Unread};
use crate::system::battery::Reading;
use crate::widgets::local::system::{CpuTimes, Memory};

/// A desktop PC: plugged in, without a battery.
const DESKTOP: Reading = Reading {
    ac_line: 1,
    battery_flag: 128,
    percent: 255,
    status_flag: 0,
    seconds_left: u32::MAX,
};

struct State {
    power: Result<Reading, Unread>,
    processor: Option<CpuTimes>,
    memory: Option<Memory>,
    listening: bool,
}

/// A handle to the fake. Clones share the same meters, so a test keeps
/// one while the code under test owns the other. It starts as a desktop PC
/// that says nothing else about itself.
#[derive(Clone)]
pub struct FakeMeters {
    state: Rc<RefCell<State>>,
}

impl Default for FakeMeters {
    fn default() -> Self {
        Self {
            state: Rc::new(RefCell::new(State {
                power: Ok(DESKTOP),
                processor: None,
                memory: None,
                listening: false,
            })),
        }
    }
}

impl FakeMeters {
    pub fn new() -> Self {
        Self::default()
    }

    /// The power state from now on, or why it cannot be read. The message
    /// that tells the app is for the test to send to the service window.
    pub fn put_power(&self, power: Result<Reading, Unread>) {
        self.state.borrow_mut().power = power;
    }

    pub fn put_processor(&self, times: Option<CpuTimes>) {
        self.state.borrow_mut().processor = times;
    }

    pub fn put_memory(&self, memory: Option<Memory>) {
        self.state.borrow_mut().memory = memory;
    }

    /// Whether the power notices were asked for.
    pub fn is_listening(&self) -> bool {
        self.state.borrow().listening
    }
}

impl Meters for FakeMeters {
    fn power(&self) -> Result<Reading, Unread> {
        self.state.borrow().power
    }

    fn listen(&mut self) -> Result<(), Unread> {
        self.power()?;
        self.state.borrow_mut().listening = true;
        Ok(())
    }

    fn processor(&self) -> Option<CpuTimes> {
        self.state.borrow().processor
    }

    fn memory(&self) -> Option<Memory> {
        self.state.borrow().memory
    }
}
