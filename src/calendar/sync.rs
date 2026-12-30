//! Keeps the calendars subscribed to up to date.
//!
//! - [`due`] and [`wake`] are the policy, pure: when each calendar is
//!   fetched again, how long to stay away from one that fails, and the one
//!   moment the caller sets a timer for. Nothing polls.
//! - The network is [`crate::net`], the transport the whole app shares. A
//!   [`Worker`] is handed its `Fetcher`, so tests run without a network.
//! - [`Worker`] is a thread that fetches and reads feeds, so neither the
//!   network nor a large feed holds up whoever draws.
//! - [`Feeds`] ties them together for the owner of the store.
//!
//! A feed is only asked for over `https`, at an address on the public
//! internet, with a limit on its size and on the time it may take, both
//! from [`limits`](super::limits). What a server said about the version it
//! sent is sent back the next time, so a feed that did not change is not
//! downloaded again. A failure becomes one short sentence without the link
//! in it.

mod feeds;
mod outcome;
mod policy;
mod worker;

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_feeds;

pub use feeds::{Feeds, Report};
pub use outcome::{Failure, Outcome, Settled, read, settle};
pub use policy::{Due, FeedState, backoff, due, wake};
pub use worker::{Done, Job, Worker};
