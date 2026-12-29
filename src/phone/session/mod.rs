//! The life of one sharing session, as a state machine without sockets or
//! clocks: the caller says what happened and when, the session says what
//! is allowed and when it is over.

use std::time::Duration;

use crate::theme::phone::{
    HEAD_TIMEOUT, IDLE_STOP, MAX_CONNECTIONS, MAX_FILE_BYTES, MAX_TOTAL_BYTES, STALL_TIMEOUT,
};

/// What a session allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_connections: usize,
    /// A connection has this long to send a complete request head.
    pub head_timeout: Duration,
    /// A transfer that moves nothing for this long is dropped.
    pub stall_timeout: Duration,
    /// The session stops after this long without a visit or transfer.
    pub idle_stop: Duration,
    pub max_file_bytes: u64,
    /// For all received files of the session together.
    pub max_total_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_connections: MAX_CONNECTIONS,
            head_timeout: HEAD_TIMEOUT,
            stall_timeout: STALL_TIMEOUT,
            idle_stop: IDLE_STOP,
            max_file_bytes: MAX_FILE_BYTES,
            max_total_bytes: MAX_TOTAL_BYTES,
        }
    }
}

/// Names one open connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConnectionId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// The page that shows the code was closed.
    PageClosed,
    /// Nobody visited or moved a file for the idle time.
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Sharing only runs while its page is showing.
    PageNotActive,
    NotRunning,
    TooManyConnections,
    FileTooLarge,
    /// The session has received as much as it accepts in total.
    SessionFull,
}

/// Something the rest of the app wants to know about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A file from the phone was saved under this name in the receive
    /// folder.
    FileReceived {
        name: String,
        bytes: u64,
    },
    /// The phone downloaded the offered file with this index completely.
    FileDownloaded {
        index: usize,
    },
    Stopped(StopReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Still sending its request; nothing proves it has the token.
    Head,
    /// Showed the token and is being answered.
    Serving,
    /// Showed the token and is moving a file in either direction.
    Transfer,
}

#[derive(Debug)]
struct Connection {
    id: ConnectionId,
    phase: Phase,
    opened: Duration,
    last_progress: Duration,
    /// Bytes of an upload that count against the total while it runs.
    reserved: u64,
}

/// One sharing session. Times are durations since any fixed moment, as
/// long as they never go backwards.
#[derive(Debug)]
pub struct Session {
    limits: Limits,
    running: bool,
    connections: Vec<Connection>,
    next_id: u64,
    last_activity: Duration,
    /// Bytes received and kept, plus what running uploads have reserved.
    claimed_bytes: u64,
    events: Vec<Event>,
}

impl Session {
    /// A session that is not running yet.
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            running: false,
            connections: Vec::new(),
            next_id: 0,
            last_activity: Duration::ZERO,
            claimed_bytes: 0,
            events: Vec::new(),
        }
    }

    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Starts sharing, which is only allowed while its page is showing.
    pub fn start(&mut self, page_active: bool, now: Duration) -> Result<(), Refusal> {
        if !page_active {
            return Err(Refusal::PageNotActive);
        }
        self.running = true;
        self.last_activity = now;
        self.claimed_bytes = 0;
        Ok(())
    }

    /// Stops sharing. Open connections stay known until they are closed,
    /// and [`Session::expired`] names them all from now on.
    pub fn stop(&mut self, reason: StopReason) {
        if self.running {
            self.running = false;
            self.events.push(Event::Stopped(reason));
        }
    }

    /// A new connection arrived.
    pub fn open(&mut self, now: Duration) -> Result<ConnectionId, Refusal> {
        if !self.running {
            return Err(Refusal::NotRunning);
        }
        if self.connections.len() >= self.limits.max_connections {
            return Err(Refusal::TooManyConnections);
        }
        let id = ConnectionId(self.next_id);
        self.next_id += 1;
        self.connections.push(Connection {
            id,
            phase: Phase::Head,
            opened: now,
            last_progress: now,
            reserved: 0,
        });
        Ok(id)
    }

    /// A connection is gone. What an unfinished upload had reserved is
    /// free again.
    pub fn close(&mut self, id: ConnectionId) {
        if let Some(index) = self.connections.iter().position(|c| c.id == id) {
            let connection = self.connections.swap_remove(index);
            self.claimed_bytes = self.claimed_bytes.saturating_sub(connection.reserved);
        }
    }

    /// The connection sent a complete request with the right token.
    pub fn admitted(&mut self, id: ConnectionId, now: Duration) {
        if let Some(connection) = self.connection(id) {
            connection.phase = Phase::Serving;
            connection.last_progress = now;
        }
    }

    /// The connection starts to move a file, which counts as activity for
    /// as long as it keeps moving.
    pub fn transfer_started(&mut self, id: ConnectionId, now: Duration) {
        if let Some(connection) = self.connection(id) {
            connection.phase = Phase::Transfer;
            connection.last_progress = now;
            self.last_activity = now;
        }
    }

    /// Bytes moved on a connection. While a file is moving, that keeps the
    /// session from going idle.
    pub fn progress(&mut self, id: ConnectionId, now: Duration) {
        if let Some(connection) = self.connection(id) {
            connection.last_progress = now;
            if connection.phase == Phase::Transfer {
                self.last_activity = now;
            }
        }
    }

    /// Someone with the token opened the page. The requests the page makes
    /// on its own do not count, or an open tab would keep sharing alive.
    pub fn visited(&mut self, now: Duration) {
        self.last_activity = now;
    }

    /// Asks room for an upload of this size on this connection.
    pub fn reserve(&mut self, id: ConnectionId, bytes: u64) -> Result<(), Refusal> {
        if !self.running {
            return Err(Refusal::NotRunning);
        }
        if bytes > self.limits.max_file_bytes {
            return Err(Refusal::FileTooLarge);
        }
        let room = self
            .limits
            .max_total_bytes
            .saturating_sub(self.claimed_bytes);
        if bytes > room {
            return Err(Refusal::SessionFull);
        }
        let Some(connection) = self.connection(id) else {
            return Err(Refusal::NotRunning);
        };
        connection.reserved += bytes;
        self.claimed_bytes += bytes;
        Ok(())
    }

    /// The upload on this connection was saved under `name`. Its bytes now
    /// count against the total for good.
    pub fn received(&mut self, id: ConnectionId, name: String, now: Duration) {
        let Some(connection) = self.connection(id) else {
            return;
        };
        let bytes = std::mem::take(&mut connection.reserved);
        self.last_activity = now;
        self.events.push(Event::FileReceived { name, bytes });
    }

    /// An offered file was sent to the phone in full.
    pub fn downloaded(&mut self, index: usize, now: Duration) {
        self.last_activity = now;
        self.events.push(Event::FileDownloaded { index });
    }

    /// Lets time pass: stops the session when it has been idle too long.
    pub fn tick(&mut self, now: Duration) {
        if self.running && now.saturating_sub(self.last_activity) >= self.limits.idle_stop {
            self.stop(StopReason::Idle);
        }
    }

    /// The connections to cut off now: too slow with their request, stalled
    /// in a transfer, or simply still open after the session stopped.
    pub fn expired(&self, now: Duration) -> Vec<ConnectionId> {
        self.connections
            .iter()
            .filter(|connection| {
                let (since, allowed) = match connection.phase {
                    Phase::Head => (connection.opened, self.limits.head_timeout),
                    Phase::Serving | Phase::Transfer => {
                        (connection.last_progress, self.limits.stall_timeout)
                    }
                };
                !self.running || now.saturating_sub(since) >= allowed
            })
            .map(|connection| connection.id)
            .collect()
    }

    /// Hands over what happened since the last call, oldest first.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn connection(&mut self, id: ConnectionId) -> Option<&mut Connection> {
        self.connections.iter_mut().find(|c| c.id == id)
    }
}

#[cfg(test)]
mod tests;
