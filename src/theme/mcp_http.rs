//! Limits and timing of the MCP endpoint on this PC.

use std::time::Duration;

/// The port asked for first. It lies below the range Windows hands out to
/// other programs by itself, and belongs to no service known by name.
pub const DEFAULT_PORT: u16 = 47_600;
/// How many ports are tried, counted from the default one.
pub const PORTS_TRIED: u16 = 20;

/// The random bytes in the key: 256 bits.
pub const KEY_BYTES: usize = 32;
/// The random bytes in the name of a session: 128 bits.
pub const SESSION_BYTES: usize = 16;

/// Most connections at a time. A question holds one until it is answered.
pub const CONNECTIONS_MAX: usize = 16;
/// Most clients at a time. The one that was quiet longest makes room.
pub const SESSIONS_MAX: usize = 32;

pub const HEAD_MAX_BYTES: usize = 16 * 1024;
pub const LINE_MAX_BYTES: usize = 8 * 1024;
pub const HEADERS_MAX: usize = 64;

/// How long a client may take to send its request.
pub const REQUEST_TIME: Duration = Duration::from_secs(10);
/// How long a client may take to read its answer.
pub const ANSWER_TIME: Duration = Duration::from_secs(10);
/// How often a client that waits for an answer gets a sign of life.
pub const ALIVE_EVERY: Duration = Duration::from_secs(15);
/// How long a finished connection stays open for the answer to arrive.
pub const LINGER: Duration = Duration::from_millis(500);
/// Most bytes taken in from a client that got its answer already.
pub const LINGER_BYTES: usize = 1024 * 1024;
/// How long to leave it when Windows cannot hand over a connection.
pub const ACCEPT_PAUSE: Duration = Duration::from_millis(250);
/// How long stopping may take to wake the thread that listens.
pub const WAKE_TIME: Duration = Duration::from_secs(1);
