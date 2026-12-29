//! The link between the running panel and its short helper processes: the
//! MCP server and the hooks of the user's AI tools.
//!
//! The panel listens on a named pipe that only the current user can open.
//! A helper connects, sends one [`Request`] in one frame, reads one
//! [`Response`] and is gone. Every step has a time limit. When no panel is
//! running the helper finds that out at once.

pub mod client;
pub mod frame;
pub mod message;
pub mod server;

pub use message::{Request, Response};

use std::io::{self, Read, Write};
use std::time::Instant;

use crate::platform::identity;
use crate::platform::pipe::{Pipe, PipeError};
use crate::profile::Profile;
use frame::FrameError;

/// The pipe on which the panel of this profile listens. Like the mutex of
/// the profile it belongs to one sign-in session, so two people signed in
/// to the same PC each reach their own panel.
pub fn endpoint(profile: &Profile) -> String {
    endpoint_in(profile.pipe_name(), identity::session_id())
}

fn endpoint_in(pipe_name: &str, session: u32) -> String {
    format!(r"\\.\pipe\{pipe_name}.{session}")
}

/// Why the panel could not be reached or understood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpcError {
    /// No panel is running for this profile.
    NoPanel,
    /// The panel was busy or too slow.
    TimedOut,
    /// The pipe is not served by this user's panel, or the name is taken.
    Foreign,
    /// The other side hung up or said something that makes no sense.
    Broken,
    /// The message does not fit in a frame.
    TooLarge,
}

impl IpcError {
    /// A sentence for the AI tool on the other end. Tools read English.
    pub const fn sentence(self) -> &'static str {
        match self {
            Self::NoPanel => "Notch is not running. Start Notch and try again.",
            Self::TimedOut => "Notch did not answer in time. Try again.",
            Self::Foreign => "The Notch that answered belongs to another user.",
            Self::Broken => "The connection to Notch broke off. Try again.",
            Self::TooLarge => "This is too large to send to Notch.",
        }
    }
}

impl From<PipeError> for IpcError {
    fn from(error: PipeError) -> Self {
        match error {
            PipeError::NotFound => Self::NoPanel,
            PipeError::Busy | PipeError::TimedOut => Self::TimedOut,
            PipeError::Foreign | PipeError::Taken => Self::Foreign,
            PipeError::Closed | PipeError::Stopped | PipeError::Os(_) => Self::Broken,
        }
    }
}

impl From<FrameError> for IpcError {
    fn from(error: FrameError) -> Self {
        match error {
            FrameError::TooLarge => Self::TooLarge,
            FrameError::Io(io::ErrorKind::TimedOut) => Self::TimedOut,
            FrameError::Io(io::ErrorKind::NotFound) => Self::NoPanel,
            FrameError::Io(io::ErrorKind::PermissionDenied) => Self::Foreign,
            FrameError::Io(_) => Self::Broken,
        }
    }
}

/// A pipe as a stream of bytes that gives up at a deadline, for [`frame`].
struct Timed<'a> {
    pipe: &'a Pipe,
    deadline: Instant,
}

impl<'a> Timed<'a> {
    const fn new(pipe: &'a Pipe, deadline: Instant) -> Self {
        Self { pipe, deadline }
    }

    fn left(&self) -> std::time::Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }
}

impl Read for Timed<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.pipe.read(buffer, self.left()).map_err(io_error)
    }
}

impl Write for Timed<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pipe.write(bytes, self.left()).map_err(io_error)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn io_error(error: PipeError) -> io::Error {
    // Never `Interrupted`: the standard library retries that for ever.
    let kind = match error {
        PipeError::NotFound => io::ErrorKind::NotFound,
        PipeError::Busy | PipeError::TimedOut => io::ErrorKind::TimedOut,
        PipeError::Closed => io::ErrorKind::BrokenPipe,
        PipeError::Foreign | PipeError::Taken => io::ErrorKind::PermissionDenied,
        PipeError::Stopped | PipeError::Os(_) => io::ErrorKind::Other,
    };
    kind.into()
}

#[cfg(test)]
mod tests;
