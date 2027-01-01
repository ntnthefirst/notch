//! Helper programs, run hidden and on a leash.
//!
//! A child never shows a window, runs below normal priority, and lives in
//! a job that ends it and everything it started when it takes too long,
//! when it is cancelled, when its owner lets go of it, or when this
//! process goes away. Its output is read without ever waiting on it, so a
//! child that hangs cannot hang us.
//!
//! The one exception is [`Command::start_apart`], for the new version of
//! this app that goes on after this one.

mod apart;
#[cfg(feature = "dev")]
mod launch;
mod leave;
pub mod quote;
mod running;
mod spawn;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::os::windows::io::OwnedHandle;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Storage::FileSystem::ReadFile;
use windows::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SEM_NOOPENFILEERRORBOX, SetErrorMode,
};
use windows::Win32::System::Pipes::PeekNamedPipe;

pub use self::apart::{Apart, First, gone_within, own_id};
#[cfg(feature = "dev")]
pub use self::launch::{Observer, Outcome};
pub use self::leave::leave;
pub use self::running::{end, running};
pub use self::spawn::Child;
use self::spawn::raw;
use crate::theme::convert::{PROCESS_OUTPUT_MAX, PROCESS_POLL};

/// A program to run, with its arguments as separate strings. Quoting is
/// done here; never pass a ready-made command line.
#[derive(Clone, Debug)]
pub struct Command {
    program: PathBuf,
    args: Vec<OsString>,
    directory: Option<PathBuf>,
    #[cfg(feature = "dev")]
    place: launch::Place,
}

impl Command {
    /// `program` is the full path of the executable: nothing is searched.
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            directory: None,
            #[cfg(feature = "dev")]
            place: launch::Place::default(),
        }
    }

    /// Adds one argument. It reaches the program exactly as given.
    pub fn arg(mut self, arg: impl Into<OsString>) -> Self {
        self.args.push(arg.into());
        self
    }

    /// The folder the program starts in. Ours when not set.
    pub fn directory(mut self, directory: impl Into<PathBuf>) -> Self {
        self.directory = Some(directory.into());
        self
    }

    #[cfg(test)]
    pub fn program(&self) -> &std::path::Path {
        &self.program
    }

    #[cfg(test)]
    pub fn args(&self) -> &[OsString] {
        &self.args
    }

    #[cfg(test)]
    pub fn started_in(&self) -> Option<&std::path::Path> {
        self.directory.as_deref()
    }

    /// Whether Windows would accept the command line. It takes at most
    /// 32 767 characters, the closing zero included.
    pub fn fits(&self) -> bool {
        const LONGEST: usize = 32_766;
        quote::wide_command_line(self.program.as_os_str(), &self.args)
            .is_some_and(|line| line.len() <= LONGEST)
    }
}

/// Makes sure that nothing going wrong in this process opens a dialog: not
/// a crash, not a missing library, not a drive without a disk. Processes
/// started from this one inherit the setting, which is the only way to
/// give it to them.
pub fn quiet_failures() {
    // SAFETY: the call only sets a flag of the process and cannot fail.
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX)
    };
}

/// What a program that ran to its end left behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub code: u32,
    /// The end of what the program wrote, when it wrote a lot.
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Why a program did not run to its end.
#[derive(Debug)]
pub enum Failure {
    /// Windows could not start or watch it.
    Failed(windows::core::Error),
    TimedOut,
    Cancelled,
}

/// Runs the program to its end and returns what it wrote.
///
/// Setting `cancel` stops it, and so does taking longer than `timeout`.
/// `tick` is called now and then while the program is busy, for progress.
pub fn run(
    command: &Command,
    timeout: Duration,
    cancel: &AtomicBool,
    tick: &mut dyn FnMut(),
) -> Result<Output, Failure> {
    let (child, out, err) = start_piped(command).map_err(Failure::Failed)?;
    let deadline = Instant::now() + timeout;
    let (mut stdout, mut stderr) = (Tail::default(), Tail::default());
    loop {
        if cancel.load(Ordering::Relaxed) {
            child.stop();
            return Err(Failure::Cancelled);
        }
        if Instant::now() >= deadline {
            child.stop();
            return Err(Failure::TimedOut);
        }
        if drain(&out, &mut stdout) | drain(&err, &mut stderr) {
            continue;
        }
        if child.exited_within(PROCESS_POLL) {
            break;
        }
        tick();
    }
    // The child is gone; take what it left in the pipes.
    while drain(&out, &mut stdout) | drain(&err, &mut stderr) {}
    Ok(Output {
        code: child.exit_code().map_err(Failure::Failed)?,
        stdout: stdout.finish(),
        stderr: stderr.finish(),
    })
}

/// Starts the program with nothing to read and with pipes to write to.
/// Returns the child and our ends of its output and its errors.
fn start_piped(command: &Command) -> windows::core::Result<(Child, OwnedHandle, OwnedHandle)> {
    let stdin = spawn::open_nul()?;
    let (out, out_child) = spawn::pipe()?;
    let (err, err_child) = spawn::pipe()?;
    // The child's ends close here, so that a pipe reports its end once
    // the child is gone.
    let child = spawn::spawn(command, Some([&stdin, &out_child, &err_child]))?;
    Ok((child, out, err))
}

/// Moves what is waiting in the pipe to `kept`, without ever blocking.
/// Returns whether there was anything.
fn drain(pipe: &OwnedHandle, kept: &mut Tail) -> bool {
    let mut waiting = 0;
    // SAFETY: the pipe handle is valid and `waiting` is a valid place for
    // the count. Nothing is read by this call.
    let peeked = unsafe { PeekNamedPipe(raw(pipe), None, 0, None, Some(&mut waiting), None) };
    // An error here only means that every writer is gone.
    if peeked.is_err() || waiting == 0 {
        return false;
    }
    let mut buffer = [0_u8; 8_192];
    let wanted = buffer.len().min(waiting as usize);
    let mut got = 0;
    // SAFETY: the buffer and the count are valid for the call. We are the
    // only reader and bytes are waiting, so this returns at once.
    let read = unsafe { ReadFile(raw(pipe), Some(&mut buffer[..wanted]), Some(&mut got), None) };
    if read.is_err() || got == 0 {
        return false;
    }
    kept.push(&buffer[..got as usize]);
    true
}

/// The last part of a stream of bytes.
#[derive(Default)]
struct Tail {
    bytes: Vec<u8>,
}

impl Tail {
    fn push(&mut self, more: &[u8]) {
        self.bytes.extend_from_slice(more);
        // Trimmed at twice the limit, so not every push moves the lot.
        if self.bytes.len() > 2 * PROCESS_OUTPUT_MAX {
            self.trim();
        }
    }

    fn trim(&mut self) {
        let extra = self.bytes.len().saturating_sub(PROCESS_OUTPUT_MAX);
        self.bytes.drain(..extra);
    }

    fn finish(mut self) -> Vec<u8> {
        self.trim();
        self.bytes
    }
}
