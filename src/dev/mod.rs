//! Development and test tooling. Only in builds with the `dev` feature.
//!
//! Everything here works without showing anything: images are drawn in
//! memory, windows only ever exist on a desktop of their own, and helper
//! processes are hidden and cannot outlive their owner.

pub mod cmdline;
pub mod desktop;
pub mod gallery;
pub mod offscreen;
pub mod process;
pub mod scenes;

use std::io;

use windows::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SEM_NOOPENFILEERRORBOX, SetErrorMode,
};

use crate::cli::DevCommand;

/// Starts the sentence that reports a dev command that could not finish.
pub const COMMAND_FAILED: &str = "The dev command failed";

/// Makes sure that nothing going wrong in this process opens a dialog: not
/// a crash, not a missing library, not a drive without a disk. Processes
/// started from this one inherit the setting.
pub fn quiet_failures() {
    // SAFETY: the call only sets a flag of the process and cannot fail.
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX)
    };
}

/// Runs one dev command to its end.
pub fn run(command: &DevCommand) -> io::Result<()> {
    match command {
        DevCommand::Render(dir) => gallery::save_all(dir).map(drop),
    }
}
