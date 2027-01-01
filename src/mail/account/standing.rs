//! An account as the settings show it, and how its connection stands.

use std::fmt;

use super::Provider;
use crate::mail::imap::Failure;

/// How things are with the connection of an account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// There is none, and none is wanted.
    Resting,
    Connecting,
    Connected,
    Failed(Failure),
}

/// An account as the settings show it.
#[derive(Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: u32,
    pub provider: Provider,
    pub address: String,
    pub standing: Standing,
}

/// Without the address.
impl fmt::Debug for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Entry({}, {:?})", self.id, self.standing)
    }
}
