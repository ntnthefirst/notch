//! What a fetch came to, and what that does to a calendar.

use std::fmt;

use super::policy::FeedState;
use super::{FetchError, Response};
use crate::calendar::date::Timestamp;
use crate::calendar::ical::{self, Feed, FeedError};
use crate::calendar::limits::MAX_VALIDATOR_BYTES;
use crate::calendar::store::Store;
use crate::strings::{Lang, Text};

/// Why a calendar was not refreshed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Offline,
    Timeout,
    TooLarge,
    NotSecure,
    /// The server no longer has the calendar, or no longer gives it to
    /// whoever has this link.
    Gone,
    /// The server answered with an error.
    Server,
    NotACalendar,
    Other,
}

impl Failure {
    /// A short sentence for the user. It says nothing about the link.
    pub fn sentence(self, lang: Lang) -> &'static str {
        let text = match self {
            Self::Offline => Text::CalendarSyncOffline,
            Self::Timeout => Text::CalendarSyncTimeout,
            Self::TooLarge => Text::CalendarTooLarge,
            Self::NotSecure => Text::CalendarSyncNotSecure,
            Self::Gone => Text::CalendarSyncGone,
            Self::Server => Text::CalendarSyncServer,
            Self::NotACalendar => Text::CalendarNotACalendar,
            Self::Other => Text::CalendarSyncFailed,
        };
        text.get(lang)
    }
}

impl From<FetchError> for Failure {
    fn from(error: FetchError) -> Self {
        match error {
            FetchError::Offline => Self::Offline,
            FetchError::Timeout => Self::Timeout,
            FetchError::TooLarge => Self::TooLarge,
            FetchError::NotSecure => Self::NotSecure,
            FetchError::Status(401 | 403 | 404 | 410) => Self::Gone,
            FetchError::Status(_) => Self::Server,
            FetchError::Other => Self::Other,
        }
    }
}

/// A fetch, read.
#[derive(Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A feed came and reads as a calendar.
    Fresh {
        feed: Box<Feed>,
        etag: Option<String>,
        modified: Option<String>,
    },
    NotModified,
    Failed(Failure),
}

/// Without what is in the feed.
impl fmt::Debug for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fresh { feed, .. } => f.debug_tuple("Fresh").field(feed).finish(),
            Self::NotModified => f.write_str("NotModified"),
            Self::Failed(failure) => f.debug_tuple("Failed").field(failure).finish(),
        }
    }
}

/// Reads what a fetch gave. A feed that reads as a calendar is first
/// handed to `keep`, as it came, for whoever keeps a copy on disk.
pub fn read(result: Result<Response, FetchError>, keep: impl FnOnce(&[u8])) -> Outcome {
    match result {
        Ok(Response::NotModified) => Outcome::NotModified,
        Ok(Response::Fresh {
            body,
            etag,
            modified,
        }) => match ical::parse(&body) {
            Ok(feed) => {
                keep(&body);
                Outcome::Fresh {
                    feed: Box::new(feed),
                    etag: etag.and_then(validator),
                    modified: modified.and_then(validator),
                }
            }
            Err(FeedError::TooLarge) => Outcome::Failed(Failure::TooLarge),
            Err(FeedError::NotACalendar) => Outcome::Failed(Failure::NotACalendar),
        },
        Err(error) => Outcome::Failed(error.into()),
    }
}

/// What a server calls a version of its feed, if it is fit to send back in
/// a header: short, and plain characters only, so it cannot start a header
/// of its own.
fn validator(value: String) -> Option<String> {
    let value = value.trim();
    let plain = |byte: u8| byte == b' ' || byte.is_ascii_graphic();
    let fits = !value.is_empty() && value.len() <= MAX_VALIDATOR_BYTES;
    (fits && value.bytes().all(plain)).then(|| value.to_owned())
}

/// What settling an outcome did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
    /// The calendar holds new events.
    Updated,
    Unchanged,
    Failed(Failure),
    /// The calendar is no longer subscribed to; the feed was dropped.
    Removed,
}

/// Puts the outcome of a fetch into the store and into what is known
/// about fetching the calendar.
pub fn settle(
    state: &mut FeedState,
    store: &mut Store,
    calendar: u32,
    outcome: Outcome,
    now: Timestamp,
) -> Settled {
    state.busy = false;
    state.asked = false;
    state.tried = Some(now);
    let settled = match outcome {
        Outcome::Fresh {
            feed,
            etag,
            modified,
        } => {
            if store.refresh(calendar, *feed).is_err() {
                return Settled::Removed;
            }
            state.etag = etag;
            state.modified = modified;
            Settled::Updated
        }
        Outcome::NotModified => Settled::Unchanged,
        Outcome::Failed(failure) => {
            state.failures = state.failures.saturating_add(1);
            return Settled::Failed(failure);
        }
    };
    state.failures = 0;
    state.fetched = Some(now);
    settled
}
