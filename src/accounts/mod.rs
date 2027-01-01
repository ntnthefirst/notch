//! Accounts with a server that keeps calendars, such as iCloud, and the
//! sync with them in both ways over CalDAV (RFC 4791).
//!
//! From the bottom up: [`secret`] has the password and what is made of it,
//! [`provider`] who the accounts are with and which servers may be told that
//! password, [`door`] sends the requests and [`xml`] and [`dav`] read the
//! answers. [`discover`] finds the calendars of an account. A [`shelf`] is
//! one of those calendars as Notch keeps it, with the changes of the user
//! that the server does not have yet, and [`sync`] brings the two together.
//! [`patch`](mod@patch) writes a change into the event as the server has it,
//! with everything Notch does not know left alone. [`saved`] keeps all of it
//! on disk and [`worker`] is the thread that talks to the servers.
//!
//! Three rules hold everywhere in here:
//!
//! - A password goes only to the servers [`Provider::trusts`] names, over
//!   `https`, and is never logged or put in a sentence.
//! - Nothing is changed or deleted on a server that the user did not change
//!   or delete in Notch, and only the version the user saw.
//! - When both sides changed an event, the server wins, and what the user
//!   wrote is handed back to be kept as an event of their own.

pub mod dav;
pub mod discover;
pub mod door;
pub mod patch;
pub mod provider;
pub mod saved;
pub mod secret;
pub mod shelf;
pub mod sync;
pub mod worker;
pub mod xml;
mod zone;

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;

pub use provider::Provider;
pub use secret::{Credential, Secret};
