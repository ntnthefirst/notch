//! Development and test tooling. Only in builds with the `dev` feature.
//!
//! Everything here works without showing anything: images are drawn in
//! memory, windows only ever exist on a desktop of their own, and helper
//! processes are hidden and cannot outlive their owner.

pub mod cmdline;
pub mod desktop;
pub mod gallery;
pub mod guard;
pub mod idle;
pub mod logo;
pub mod offscreen;
pub mod process;
pub mod report;
pub mod scenes;
pub mod stress;
pub mod svg;
pub mod usage;

use std::io;
use std::thread;
use std::time::Duration;

use windows::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SEM_NOOPENFILEERRORBOX, SetErrorMode,
};

use crate::cli::DevCommand;
use crate::profile::Profile;
use report::Report;

/// Starts the sentence that reports a dev command that could not finish.
pub const COMMAND_FAILED: &str = "The dev command failed";

/// How long `--idle` stays alive. Longer than any harness waits for a
/// child, and short enough that a leaked one soon ends by itself.
const IDLE: Duration = Duration::from_secs(30);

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
pub fn run(command: &DevCommand, profile: &Profile) -> io::Result<()> {
    match command {
        DevCommand::Render(dir) => gallery::save_all(dir).map(drop),
        DevCommand::Compare { from, to } => logo::compare::save(from, to).map(drop),
        DevCommand::Logo(dir) => logo::assets::save(dir).map(drop),
        DevCommand::Report(file) => Report::gather(profile)?.write(file),
        DevCommand::Idle => {
            thread::sleep(IDLE);
            Ok(())
        }
        DevCommand::Stress(file) => std::fs::write(file, stress::run()?),
        DevCommand::IdleCost(file) => std::fs::write(file, idle::measure()?),
    }
}
