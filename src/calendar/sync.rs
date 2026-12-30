//! Keeps the calendars subscribed to up to date.
//!
//! - [`due`] and [`wake`] are the policy, pure: when each calendar is
//!   fetched again, how long to stay away from one that fails, and the one
//!   moment the caller sets a timer for. Nothing polls.
//! - [`Fetch`] is the network, behind a trait so the transport lives
//!   elsewhere and tests run without one.
//! - [`Worker`] is a thread that fetches and reads feeds, so neither the
//!   network nor a large feed holds up whoever draws.
//! - [`Feeds`] ties them together for the owner of the store.
//!
//! A feed is only asked for over `https`, with a limit on its size and on
//! the time it may take, both from [`limits`](super::limits). What a server
//! said about the version it sent is sent back the next time, so a feed
//! that did not change is not downloaded again. A failure becomes one short
//! sentence without the link in it.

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

use std::fmt;
use std::time::Duration;

pub use feeds::{Feeds, Report};
pub use outcome::{Failure, Outcome, Settled, read, settle};
pub use policy::{Due, FeedState, backoff, due, wake};
pub use worker::{Done, Job, Worker};

/// What to ask a server for.
pub struct Request<'a> {
    pub link: &'a str,
    /// What the server called the version it sent last time, to send back
    /// as `If-None-Match` and `If-Modified-Since`.
    pub etag: Option<&'a str>,
    pub modified: Option<&'a str>,
    /// The answer is given up on beyond this size.
    pub max_bytes: usize,
    /// And when it takes longer than this.
    pub timeout: Duration,
}

/// Without the link, which gives access to the calendar.
impl fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field(
                "conditional",
                &(self.etag.is_some() || self.modified.is_some()),
            )
            .field("max_bytes", &self.max_bytes)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

/// What a server answered.
#[derive(Clone, PartialEq, Eq)]
pub enum Response {
    /// The feed, and what the server calls this version of it: the `ETag`
    /// and `Last-Modified` headers.
    Fresh {
        body: Vec<u8>,
        etag: Option<String>,
        modified: Option<String>,
    },
    /// The feed is still the version the request named.
    NotModified,
}

/// Sizes only: a feed is somebody's calendar.
impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fresh { body, .. } => f
                .debug_struct("Fresh")
                .field("bytes", &body.len())
                .finish_non_exhaustive(),
            Self::NotModified => f.write_str("NotModified"),
        }
    }
}

/// Why a fetch gave no answer to work with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchError {
    /// No network, or the server cannot be found or reached.
    Offline,
    Timeout,
    /// The answer is larger than the request allows.
    TooLarge,
    /// The link is not `https`, or the connection could not be secured.
    NotSecure,
    /// The server answered with this status instead of a feed.
    Status(u16),
    Other,
}

/// The network. An implementation asks for exactly the link it is given,
/// over `https` only, follows no redirect to anything else, and keeps to
/// the limits of the request.
pub trait Fetch: Send {
    fn fetch(&self, request: &Request<'_>) -> Result<Response, FetchError>;
}
