//! The socket of one client. Every wait has an end, and nothing is asked
//! of the processor in between.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::time::{Duration, Instant};

use crate::platform::sockets::{wait_readable, wait_writable};
use crate::theme::mcp_http::{LINGER, LINGER_BYTES};

const CHUNK: usize = 2048;

pub(super) struct Link {
    stream: TcpStream,
    until: Instant,
}

impl Link {
    /// `time` is for everything up to the next [`Link::allow`].
    pub(super) fn new(stream: TcpStream, time: Duration) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        // Small pieces of an answer are not held back to make one big one.
        stream.set_nodelay(true)?;
        Ok(Self {
            stream,
            until: Instant::now() + time,
        })
    }

    pub(super) fn allow(&mut self, time: Duration) {
        self.until = Instant::now() + time;
    }

    fn left(&self) -> Option<Duration> {
        let left = self.until.saturating_duration_since(Instant::now());
        (!left.is_zero()).then_some(left)
    }

    /// Reads what has arrived, waiting for it when there is nothing yet.
    /// Nothing when the client is gone or too slow.
    pub(super) fn read(&mut self, buffer: &mut [u8]) -> Option<usize> {
        loop {
            let left = self.left()?;
            match self.stream.read(buffer) {
                Ok(0) => return None,
                Ok(count) => return Some(count),
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    wait_readable(&self.stream, left).ok()?;
                }
                Err(_) => return None,
            }
        }
    }

    /// Writes everything. Nothing when the client is gone or too slow.
    pub(super) fn write_all(&mut self, mut bytes: &[u8]) -> Option<()> {
        while !bytes.is_empty() {
            let left = self.left()?;
            match self.stream.write(bytes) {
                Ok(0) => return None,
                Ok(count) => bytes = &bytes[count..],
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    wait_writable(&self.stream, left).ok()?;
                }
                Err(_) => return None,
            }
        }
        Some(())
    }

    /// Lets `time` pass. `false` as soon as the client hangs up.
    pub(super) fn is_there_after(&mut self, time: Duration) -> bool {
        let until = Instant::now() + time;
        let mut chunk = [0_u8; CHUNK];
        loop {
            let left = until.saturating_duration_since(Instant::now());
            match wait_readable(&self.stream, left) {
                Ok(false) => return true,
                Ok(true) => {}
                Err(_) => return false,
            }
            // A client has nothing more to say; what it does say is lost.
            match self.stream.read(&mut chunk) {
                Ok(0) => return false,
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(_) => return false,
            }
            if left.is_zero() {
                return true;
            }
        }
    }

    /// Ends the connection so that the answer arrives: closing with unread
    /// data would reset it, and could cost the client the answer.
    pub(super) fn finish(mut self) {
        let _ = self.stream.shutdown(Shutdown::Write);
        self.allow(LINGER);
        let mut chunk = [0_u8; CHUNK];
        let mut taken = 0;
        while taken < LINGER_BYTES {
            match self.read(&mut chunk) {
                Some(count) => taken += count,
                None => break,
            }
        }
    }
}
