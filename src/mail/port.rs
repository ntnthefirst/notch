//! The connection to a mail server, behind a trait: a test profile gets a
//! server in memory.

#[cfg(any(test, feature = "dev"))]
pub mod fake;
mod system;

pub use system::SystemDial;

use super::Failure;

/// What a connection tells, on a thread of its own.
pub enum Heard {
    Bytes(Vec<u8>),
    /// Nothing more comes.
    Closed,
}

/// Where a connection leaves what it hears.
pub type Hear = Box<dyn Fn(Heard) + Send + Sync>;

/// Opens connections.
pub trait Dial: Send + Sync {
    /// Connects to `host`, encrypted from the first byte and only when
    /// Windows trusts who answers. Blocks until it is there.
    fn dial(&self, host: &str, hear: Hear) -> Result<Box<dyn Wire>, Failure>;
}

/// A connection. Dropping it ends it.
pub trait Wire {
    /// Sends all of it.
    fn send(&mut self, bytes: &[u8]) -> Result<(), Failure>;

    /// Listens for the next bytes, which come as one [`Heard`]. Asked
    /// again after each: a server cannot send faster than it is read.
    fn listen(&mut self) -> Result<(), Failure>;
}
