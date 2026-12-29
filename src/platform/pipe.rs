//! Named pipes that only the current user can open, with a time limit on
//! every wait.
//!
//! The server end takes one client at a time. Both ends check the other:
//! the server through the access rules on the pipe, the client by looking
//! at who owns the pipe it reached. Nothing here blocks for longer than it
//! was told to, so a stuck or hostile process on the other end costs a
//! known amount of time and no more.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING, ERROR_NO_DATA,
    ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED,
    ERROR_SEM_TIMEOUT, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_OBJECT_0, WIN32_ERROR,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE,
    OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
    WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
};
use windows::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::core::{Error, HSTRING, PCWSTR};

use super::identity::{self, OwnerOnly};

/// Size of the pipe's buffers. A whole message fits, so a write does not
/// have to wait for the other side to read.
const BUFFER_BYTES: u32 = 64 * 1024 + 16;

/// The longest single wait, so that no duration turns into "forever".
const LONGEST_WAIT_MS: u128 = 60_000;

/// Why a pipe call did not do what was asked.
#[derive(Debug)]
pub enum PipeError {
    /// Nobody serves a pipe by this name.
    NotFound,
    /// The server stayed busy with other clients for the whole wait.
    Busy,
    /// The other side did not read or write in time.
    TimedOut,
    /// The other side closed the pipe.
    Closed,
    /// The pipe is served by another user, or closed to this one.
    Foreign,
    /// Someone already serves a pipe by this name.
    Taken,
    /// The wait was called off through a [`Stopper`].
    Stopped,
    Os(Error),
}

impl From<Error> for PipeError {
    fn from(error: Error) -> Self {
        match WIN32_ERROR::from_error(&error) {
            Some(ERROR_FILE_NOT_FOUND) => Self::NotFound,
            Some(ERROR_PIPE_BUSY) => Self::Busy,
            Some(ERROR_BROKEN_PIPE | ERROR_NO_DATA | ERROR_PIPE_NOT_CONNECTED) => Self::Closed,
            Some(ERROR_ACCESS_DENIED) => Self::Foreign,
            _ => Self::Os(error),
        }
    }
}

/// One end of a pipe.
#[derive(Debug)]
pub struct Pipe {
    handle: OwnedHandle,
    /// Signalled when the operation in flight has ended.
    done: OwnedHandle,
}

impl Pipe {
    fn new(handle: OwnedHandle) -> Result<Self, PipeError> {
        Ok(Self {
            handle,
            done: event()?,
        })
    }

    fn raw(&self) -> HANDLE {
        HANDLE(self.handle.as_raw_handle())
    }

    /// Reads what is there, up to the size of `buffer`. Waits at most
    /// `timeout` for the first byte.
    pub fn read(&self, buffer: &mut [u8], timeout: Duration) -> Result<usize, PipeError> {
        self.transfer(timeout, |overlapped| {
            // SAFETY: the handle is open. `buffer` and `overlapped` stay
            // valid until the read has ended: `transfer` does not return
            // before that, not even when it gives up waiting.
            unsafe { ReadFile(self.raw(), Some(buffer), None, Some(overlapped)) }
        })
    }

    /// Writes `bytes`. Waits at most `timeout` for room in the pipe.
    pub fn write(&self, bytes: &[u8], timeout: Duration) -> Result<usize, PipeError> {
        self.transfer(timeout, |overlapped| {
            // SAFETY: as for `read`: the handle is open, and `bytes` and
            // `overlapped` outlive the write.
            unsafe { WriteFile(self.raw(), Some(bytes), None, Some(overlapped)) }
        })
    }

    /// Runs one overlapped operation to its end and gives back how many
    /// bytes it moved.
    fn transfer(
        &self,
        timeout: Duration,
        start: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>,
    ) -> Result<usize, PipeError> {
        let mut overlapped = OVERLAPPED {
            hEvent: HANDLE(self.done.as_raw_handle()),
            ..Default::default()
        };
        match start(&mut overlapped) {
            Ok(()) => {}
            Err(error) if is(&error, ERROR_IO_PENDING) => {
                if !wait(overlapped.hEvent, millis(timeout)) {
                    return self.give_up(&overlapped, PipeError::TimedOut);
                }
            }
            Err(error) => return Err(error.into()),
        }
        self.moved(&overlapped, false)
    }

    /// Calls off the operation in flight and waits until it has let go of
    /// `overlapped` and of the caller's buffer.
    fn give_up(&self, overlapped: &OVERLAPPED, why: PipeError) -> Result<usize, PipeError> {
        // SAFETY: the handle is open and `overlapped` belongs to an
        // operation that was started on it.
        let _ = unsafe { CancelIoEx(self.raw(), Some(&raw const *overlapped)) };
        match self.moved(overlapped, true) {
            // It ended by itself just before it could be called off.
            Ok(moved) => Ok(moved),
            Err(PipeError::Os(error)) if is(&error, ERROR_OPERATION_ABORTED) => Err(why),
            Err(other) => Err(other),
        }
    }

    fn moved(&self, overlapped: &OVERLAPPED, wait: bool) -> Result<usize, PipeError> {
        let mut moved = 0_u32;
        // SAFETY: the handle is open, `overlapped` belongs to an operation
        // on it, and `moved` is valid for the write.
        unsafe { GetOverlappedResult(self.raw(), overlapped, &mut moved, wait) }?;
        Ok(moved as usize)
    }
}

/// The server end of a pipe, before and between clients.
#[derive(Debug)]
pub struct Listener {
    pipe: Pipe,
    stop: OwnedHandle,
}

/// Calls off a [`Listener::accept`] from another thread.
#[derive(Debug)]
pub struct Stopper {
    stop: OwnedHandle,
}

impl Stopper {
    pub fn stop(&self) {
        // SAFETY: the event handle is open for as long as `self` lives.
        let _ = unsafe { SetEvent(HANDLE(self.stop.as_raw_handle())) };
    }
}

/// Creates the pipe `name` for the current user only. Fails with
/// [`PipeError::Taken`] when someone already serves that name.
pub fn listen(name: &str) -> Result<Listener, PipeError> {
    let security = OwnerOnly::new()?;
    let attributes = security.attributes();
    let name = HSTRING::from(name);
    // SAFETY: `name` is a valid null-terminated string, and `attributes`
    // and the descriptor it points to (`security`) outlive the call.
    let raw = unsafe {
        CreateNamedPipeW(
            &name,
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            BUFFER_BYTES,
            BUFFER_BYTES,
            0,
            Some(&raw const attributes),
        )
    };
    if raw.is_invalid() {
        return Err(match Error::from_win32().into() {
            PipeError::Busy | PipeError::Foreign => PipeError::Taken,
            other => other,
        });
    }
    // SAFETY: the handle was just returned to us and nothing else owns it.
    let handle = unsafe { OwnedHandle::from_raw_handle(raw.0) };
    Ok(Listener {
        pipe: Pipe::new(handle)?,
        stop: event()?,
    })
}

impl Listener {
    pub fn stopper(&self) -> Result<Stopper, PipeError> {
        let stop = self.stop.try_clone().map_err(|_| Error::from_win32())?;
        Ok(Stopper { stop })
    }

    /// Whether [`Stopper::stop`] was called. Waits up to `timeout` for it.
    pub fn stopped(&self, timeout: Duration) -> bool {
        wait(HANDLE(self.stop.as_raw_handle()), millis(timeout))
    }

    /// Waits for the next client, for as long as it takes. The client is
    /// let go when the value that comes back is dropped.
    pub fn accept(&self) -> Result<Connected<'_>, PipeError> {
        let pipe = &self.pipe;
        let mut overlapped = OVERLAPPED {
            hEvent: HANDLE(pipe.done.as_raw_handle()),
            ..Default::default()
        };
        // SAFETY: the handle is open, and `overlapped` stays valid until
        // the wait for a client has ended: every path below sees to that.
        match unsafe { ConnectNamedPipe(pipe.raw(), Some(&raw mut overlapped)) } {
            Ok(()) => {}
            // A client slipped in before the call. It may even have left
            // again; what it wrote is still there to read.
            Err(error) if is(&error, ERROR_PIPE_CONNECTED) || is(&error, ERROR_NO_DATA) => {}
            Err(error) if is(&error, ERROR_IO_PENDING) => {
                let events = [overlapped.hEvent, HANDLE(self.stop.as_raw_handle())];
                // SAFETY: both handles are open events.
                let woke = unsafe { WaitForMultipleObjects(&events, false, INFINITE) };
                if woke != WAIT_OBJECT_0 {
                    pipe.give_up(&overlapped, PipeError::Stopped)?;
                    // A client that connected in that last instant is
                    // turned away: the server is closing.
                    drop(Connected { pipe });
                    return Err(PipeError::Stopped);
                }
                pipe.moved(&overlapped, false)?;
            }
            Err(error) => return Err(error.into()),
        }
        Ok(Connected { pipe })
    }
}

/// A client on the server end of the pipe.
#[derive(Debug)]
pub struct Connected<'a> {
    pipe: &'a Pipe,
}

impl Connected<'_> {
    pub const fn pipe(&self) -> &Pipe {
        self.pipe
    }
}

impl Drop for Connected<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle is the open server end of a pipe.
        let _ = unsafe { DisconnectNamedPipe(self.pipe.raw()) };
    }
}

/// Opens the pipe `name` as a client. Waits at most `timeout` when the
/// server is busy with someone else. A pipe that another user serves is
/// refused.
pub fn connect(name: &str, timeout: Duration) -> Result<Pipe, PipeError> {
    let wide = HSTRING::from(name);
    let deadline = Instant::now() + timeout;
    loop {
        // SAFETY: `wide` is a valid null-terminated string. The flags let
        // the server see who we are, but not act as us.
        let opened = unsafe {
            CreateFileW(
                &wide,
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                HANDLE::default(),
            )
        };
        match opened {
            Ok(raw) => {
                // SAFETY: the handle was just returned to us and nothing
                // else owns it.
                let handle = unsafe { OwnedHandle::from_raw_handle(raw.0) };
                let pipe = Pipe::new(handle)?;
                let ours = identity::owner_sid(pipe.raw())? == identity::user_sid()?;
                return if ours {
                    Ok(pipe)
                } else {
                    Err(PipeError::Foreign)
                };
            }
            Err(error) if is(&error, ERROR_PIPE_BUSY) => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(PipeError::Busy);
                }
                // SAFETY: `wide` is a valid null-terminated string. Zero
                // would mean the server's default wait, so at least one.
                let _ = unsafe { WaitNamedPipeW(&wide, millis(left).max(1)) };
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// Whether anyone serves a pipe by this name right now. Answers at once,
/// also when the server is busy, and takes up none of the server's time.
pub fn exists(name: &str) -> bool {
    let wide = HSTRING::from(name);
    // SAFETY: `wide` is a valid null-terminated string.
    if unsafe { WaitNamedPipeW(&wide, 1) }.as_bool() {
        return true;
    }
    // No free end within the wait still means that there is a server.
    is(&Error::from_win32(), ERROR_SEM_TIMEOUT)
}

/// An event that stays signalled until it is used again.
fn event() -> Result<OwnedHandle, PipeError> {
    // SAFETY: no name and no attributes: nothing is borrowed.
    let raw = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }?;
    // SAFETY: the handle was just returned to us and nothing else owns it.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw.0) })
}

/// Waits for `event`. True when it was signalled in time.
fn wait(event: HANDLE, timeout_ms: u32) -> bool {
    // SAFETY: the callers pass the handle of an open event.
    unsafe { WaitForSingleObject(event, timeout_ms) == WAIT_OBJECT_0 }
}

fn is(error: &Error, code: WIN32_ERROR) -> bool {
    WIN32_ERROR::from_error(error) == Some(code)
}

/// A duration in whole milliseconds, rounded up and never endless.
fn millis(duration: Duration) -> u32 {
    let rounded = duration.as_micros().div_ceil(1_000).min(LONGEST_WAIT_MS);
    u32::try_from(rounded).unwrap_or(u32::MAX - 1)
}

#[cfg(test)]
mod tests;
