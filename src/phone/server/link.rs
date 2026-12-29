//! A connection's socket. Every wait on it is a short one, after which the
//! session is asked whether the connection may go on. That is how a slow
//! or silent client is cut off, and how a stop takes effect at once.

use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::time::Instant;

use super::super::session::ConnectionId;
use super::Shared;
use crate::platform::sockets::{wait_readable, wait_writable};
use crate::theme::phone::{LINGER, LINGER_BYTES, WAIT_SLICE};

const DRAIN_BYTES: usize = 2048;

/// An open connection. Dropping it gives its place in the session back,
/// however the thread that served it ended.
pub struct Link {
    pub shared: Arc<Shared>,
    pub id: ConnectionId,
    stream: TcpStream,
}

impl Link {
    /// `stream` must be in non-blocking mode.
    pub fn new(shared: Arc<Shared>, id: ConnectionId, stream: TcpStream) -> Self {
        Self { shared, id, stream }
    }

    /// Whether the session wants this connection gone: out of time, or
    /// sharing has stopped.
    fn expired(&self) -> bool {
        self.shared
            .session(|session, now| session.is_expired(self.id, now))
    }

    /// Reads what has arrived, waiting for it when there is nothing yet.
    /// `None` when the client is gone or the connection has to end.
    pub fn read(&mut self, buffer: &mut [u8]) -> Option<usize> {
        loop {
            if self.expired() {
                return None;
            }
            match self.stream.read(buffer) {
                Ok(0) => return None,
                Ok(count) => return Some(count),
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    wait_readable(&self.stream, WAIT_SLICE).ok()?;
                }
                Err(_) => return None,
            }
        }
    }

    /// Writes everything, waiting whenever the client is not keeping up.
    /// `None` when the client is gone or the connection has to end.
    pub fn write_all(&mut self, mut bytes: &[u8]) -> Option<()> {
        while !bytes.is_empty() {
            if self.expired() {
                return None;
            }
            match self.stream.write(bytes) {
                Ok(0) => return None,
                Ok(count) => bytes = &bytes[count..],
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    wait_writable(&self.stream, WAIT_SLICE).ok()?;
                }
                Err(_) => return None,
            }
        }
        Some(())
    }

    /// Ends the connection so that the answer arrives: say that nothing
    /// more will be sent, then take in what the client was still sending
    /// for a moment. Closing with unread data would reset the connection
    /// and could cost the client the answer.
    pub fn finish(mut self) {
        let _ = self.stream.shutdown(Shutdown::Write);
        let started = Instant::now();
        let mut chunk = [0_u8; DRAIN_BYTES];
        let mut taken = 0;
        while taken < LINGER_BYTES {
            let left = LINGER.saturating_sub(started.elapsed());
            if left.is_zero() || self.expired() {
                break;
            }
            match self.stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(count) => taken += count,
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    if wait_readable(&self.stream, left.min(WAIT_SLICE)).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.shared.session(|session, _| session.close(self.id));
    }
}
