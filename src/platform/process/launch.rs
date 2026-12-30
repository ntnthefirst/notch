//! Children of the test harness: started on a desktop of their own, with
//! their output in a file, and held by the code that started them.
//!
//! Only dev builds start a child this way. The app itself runs a helper
//! to its end with [`super::run`].

use std::fs::File;
use std::io;
use std::os::windows::io::OwnedHandle;
use std::path::PathBuf;
use std::time::Duration;

use windows::Win32::System::Threading::GetProcessId;
use windows::core::Result;

use super::Command;
use super::spawn::{self, Child, exited_within, raw};

/// Where a child of the harness lives and writes.
#[derive(Clone, Debug, Default)]
pub(super) struct Place {
    pub desktop: Option<String>,
    pub output: Option<PathBuf>,
}

impl Command {
    /// Starts the program on the desktop with this name, in the form
    /// `window station\desktop`, instead of the desktop of the calling
    /// process.
    pub fn on_desktop(mut self, startup_name: impl Into<String>) -> Self {
        self.place.desktop = Some(startup_name.into());
        self
    }

    /// Sends everything the program prints, errors included, to this file.
    /// The file is created, or emptied when it exists.
    pub fn output_to(mut self, file: impl Into<PathBuf>) -> Self {
        self.place.output = Some(file.into());
        self
    }

    /// Starts the program and hands it to the caller, who decides how
    /// long to wait for it. Dropping the [`Child`] stops it.
    pub fn start(&self) -> Result<Child> {
        let Some(path) = &self.place.output else {
            return spawn::spawn(self, None);
        };
        let file = OwnedHandle::from(File::create(path)?);
        spawn::make_inheritable(&file)?;
        // Input stays empty: a hidden child has nobody to read from.
        let nothing = spawn::open_nul()?;
        spawn::spawn(self, Some([&nothing, &file, &file]))
    }
}

/// How a wait for a child ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The process ended by itself, with this exit code.
    Exited(u32),
    /// The process was still running when the time was up, and was stopped.
    TimedOut,
}

impl Child {
    /// The process id.
    pub fn id(&self) -> u32 {
        // SAFETY: the handle is open, as `self` owns it.
        unsafe { GetProcessId(raw(&self.process)) }
    }

    /// Waits for the process to end. When it has not ended after
    /// `timeout` it is stopped, together with anything it started.
    pub fn wait(&self, timeout: Duration) -> Result<Outcome> {
        if !self.exited_within(timeout) {
            self.stop();
            return Ok(Outcome::TimedOut);
        }
        Ok(Outcome::Exited(self.exit_code()?))
    }

    /// A second pair of eyes on the process, which stays valid after this
    /// `Child` is gone.
    pub fn observer(&self) -> io::Result<Observer> {
        Ok(Observer {
            process: self.process.try_clone()?,
        })
    }
}

/// Watches a process without owning it: it can only tell whether the
/// process still runs.
#[derive(Debug)]
pub struct Observer {
    process: OwnedHandle,
}

impl Observer {
    /// Whether the process has ended, waiting up to `timeout` for that.
    pub fn is_gone_within(&self, timeout: Duration) -> bool {
        exited_within(&self.process, timeout)
    }
}
