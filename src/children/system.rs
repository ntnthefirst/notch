//! The real programs, run hidden and on a leash.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::{Children, Command, Failure, Output};
use crate::platform::process;

/// The programs of this PC. Making it starts nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemChildren;

impl Children for SystemChildren {
    fn run(
        &self,
        command: &Command,
        timeout: Duration,
        cancel: &AtomicBool,
        tick: &mut dyn FnMut(),
    ) -> Result<Output, Failure> {
        process::run(command, timeout, cancel, tick)
    }
}
