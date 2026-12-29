//! Helper programs, run hidden and on a leash.
//!
//! A child never shows a window, runs below normal priority, and lives in
//! a job that ends it and everything it started when it takes too long,
//! when it is cancelled, or when this process goes away. Its output is
//! read without ever waiting on it, so a child that hangs cannot hang us.

pub mod quote;
mod spawn;
#[cfg(test)]
mod tests;

use std::os::windows::io::OwnedHandle;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::Storage::FileSystem::ReadFile;
use windows::Win32::System::JobObjects::TerminateJobObject;
use windows::Win32::System::Pipes::PeekNamedPipe;
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};

use self::spawn::{Child, raw};
use crate::theme::convert::{PROCESS_KILL_WAIT, PROCESS_OUTPUT_MAX, PROCESS_POLL};

/// A program to run, with its arguments as separate strings. Quoting is
/// done here; never pass a ready-made command line.
#[derive(Clone, Debug)]
pub struct Command {
    program: PathBuf,
    args: Vec<String>,
    directory: Option<PathBuf>,
    timeout: Duration,
}

impl Command {
    /// `program` is the full path of the executable: nothing is searched.
    pub fn new(program: impl Into<PathBuf>, timeout: Duration) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            directory: None,
            timeout,
        }
    }

    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    /// The folder the program starts in. Ours when not set.
    pub fn directory(mut self, directory: impl Into<PathBuf>) -> Self {
        self.directory = Some(directory.into());
        self
    }

    /// Whether Windows would accept the command line. It takes at most
    /// 32 767 characters, the closing zero included.
    pub fn fits(&self) -> bool {
        const LONGEST: usize = 32_766;
        self.program
            .to_str()
            .and_then(|program| quote::command_line(program, &self.args))
            .is_some_and(|line| line.encode_utf16().count() <= LONGEST)
    }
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
/// Setting `cancel` stops it, and so does its timeout. `tick` is called
/// now and then while the program is busy, for progress.
pub fn run(
    command: &Command,
    cancel: &AtomicBool,
    tick: &mut dyn FnMut(),
) -> Result<Output, Failure> {
    let child = spawn::spawn(command).map_err(Failure::Failed)?;
    let deadline = Instant::now() + command.timeout;
    let (mut stdout, mut stderr) = (Tail::default(), Tail::default());
    loop {
        if cancel.load(Ordering::Relaxed) {
            stop(&child);
            return Err(Failure::Cancelled);
        }
        if Instant::now() >= deadline {
            stop(&child);
            return Err(Failure::TimedOut);
        }
        if drain(&child.stdout, &mut stdout) | drain(&child.stderr, &mut stderr) {
            continue;
        }
        if exited(&child.process, PROCESS_POLL) {
            break;
        }
        tick();
    }
    // The child is gone; take what it left in the pipes.
    while drain(&child.stdout, &mut stdout) | drain(&child.stderr, &mut stderr) {}
    let mut code = 0;
    // SAFETY: the process handle is valid and `code` is a valid place for
    // the answer.
    unsafe { GetExitCodeProcess(raw(&child.process), &mut code) }.map_err(Failure::Failed)?;
    Ok(Output {
        code,
        stdout: stdout.finish(),
        stderr: stderr.finish(),
    })
}

/// Ends the child and everything it started, and waits for it to be gone
/// so the files it held are free again.
fn stop(child: &Child) {
    // SAFETY: the job handle is valid for as long as `child` lives.
    let _ = unsafe { TerminateJobObject(raw(&child.job), 1) };
    exited(&child.process, PROCESS_KILL_WAIT);
}

fn exited(process: &OwnedHandle, wait: Duration) -> bool {
    let milliseconds = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX - 1);
    // SAFETY: the process handle is valid and may be waited on.
    unsafe { WaitForSingleObject(raw(process), milliseconds) == WAIT_OBJECT_0 }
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
