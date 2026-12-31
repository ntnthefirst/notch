//! Development and test tooling. Only in builds with the `dev` feature.
//!
//! Everything here works without showing anything: images are drawn in
//! memory, windows only ever exist on a desktop of their own, and helper
//! processes are hidden and cannot outlive their owner.

pub mod desktop;
pub mod gallery;
pub mod guard;
pub mod hum;
pub mod idle;
pub mod logo;
pub mod offscreen;
pub mod report;
pub mod sample;
pub mod scenes;
pub mod start;
pub mod stress;
pub mod svg;
pub mod usage;

use std::io;
use std::thread;
use std::time::Duration;

use crate::cli::DevCommand;
pub use crate::platform::process::quiet_failures;
use crate::profile::Profile;
use crate::settings::Settings;
use report::Report;

/// Starts the sentence that reports a dev command that could not finish.
pub const COMMAND_FAILED: &str = "The dev command failed";

/// How long `--idle` stays alive. Longer than any harness waits for a
/// child, and short enough that a leaked one soon ends by itself.
const IDLE: Duration = Duration::from_secs(30);

/// The first line of a report about the whole app: which parts the
/// numbers are about.
const WHOLE_APP: &str = "the whole app with a test profile; the tray, the shortcuts and the \
                         watch for full-screen are stand-ins\n";

/// The settings of an app that has run before: the measurements are not
/// of the first run.
fn used_settings() -> Settings {
    let mut settings = Settings::default();
    settings.general.first_run_done = true;
    settings
}

/// A test profile for a dev command that runs the whole app on a hidden
/// desktop, so that the tray, the shortcuts and the windows of the user
/// are never the real ones. Its folder goes when this is dropped, so the
/// app has to be gone first.
struct Lodging(Profile);

impl Lodging {
    fn new(run: &str) -> Self {
        let folder = format!("notch-{run}-{}", std::process::id());
        Self(Profile::test(&std::env::temp_dir().join(folder)))
    }
}

impl Drop for Lodging {
    fn drop(&mut self) {
        // Only ever the folder named above, which no other run shares. When
        // it cannot go, a few small files stay in the temporary folder.
        let _ = std::fs::remove_dir_all(self.0.data_dir());
    }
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
