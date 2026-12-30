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
pub mod sample;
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

/// The first line of a report about the whole app: which parts the
/// numbers are about.
const WHOLE_APP: &str = "the whole app with a test profile; the tray, the shortcuts and the \
                         watch for full-screen are stand-ins\n";

/// A test profile for a dev command that runs the whole app on a hidden
/// desktop, so that the tray, the shortcuts and the windows of the user
/// are never the real ones. Its folder only gives the profile its names:
/// nothing is written there.
fn profile_for(run: &str) -> Profile {
    let folder = format!("notch-{run}-{}", std::process::id());
    Profile::test(&std::env::temp_dir().join(folder))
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
