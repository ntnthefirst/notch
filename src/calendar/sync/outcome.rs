//! What a fetch came to, and what that does to a calendar.

use std::fmt;

use super::policy::FeedState;
use crate::calendar::date::Timestamp;
use crate::calendar::ical::{self, Feed, FeedError};
use crate::calendar::limits::MAX_VALIDATOR_BYTES;
use crate::calendar::store::Store;
use crate::net::{FetchError, FollowError, Response, UrlError};
use crate::strings::{Lang, Text};

/// The answer that comes with a feed.
const OK: u16 = 200;
/// The feed is still the version the request named.
const NOT_MODIFIED: u16 = 304;

/// Why a calendar was not refreshed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Offline,
    Timeout,
    TooLarge,
    /// The connection could not be secured, or the server sends the
    /// request on to an address the app will not ask.
    NotSecure,
    /// The link leads to this computer or the user's own network.
    Local,
    /// The link is not an address the app can ask.
    BadLink,
    /// The server no longer has the calendar, or no longer gives it to
    /// whoever has this link.
    Gone,
    /// The server answered with an error.
    Server,
    NotACalendar,
    /// The server does not take the name and the password of the account.
    SignIn,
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
            Self::Local => Text::CalendarSyncLocal,
            Self::BadLink => Text::CalendarSyncBadLink,
            Self::Gone => Text::CalendarSyncGone,
            Self::Server => Text::CalendarSyncServer,
            Self::NotACalendar => Text::CalendarNotACalendar,
            Self::SignIn => Text::AccountSignIn,
            Self::Other => Text::CalendarSyncFailed,
        };
        text.get(lang)
    }
}

impl From<FollowError> for Failure {
    fn from(error: FollowError) -> Self {
        match error {
            FollowError::Fetch(FetchError::Unreachable) => Self::Offline,
            FollowError::Fetch(FetchError::Timeout) => Self::Timeout,
            FollowError::Fetch(FetchError::TooLarge) => Self::TooLarge,
            FollowError::Fetch(FetchError::Insecure) | FollowError::Redirect => Self::NotSecure,
            FollowError::Fetch(FetchError::Local) => Self::Local,
            FollowError::Fetch(FetchError::Failed) => Self::Other,
            // Only a server that is set up wrongly keeps sending on.
            FollowError::TooManyRedirects => Self::Server,
        }
    }
}

/// For a link that was taken when the calendar was added and turns out
/// not to be an address the app will ask.
impl From<UrlError> for Failure {
    fn from(error: UrlError) -> Self {
        match error {
            UrlError::Local => Self::Local,
            UrlError::NotHttps => Self::NotSecure,
            UrlError::TooLong
            | UrlError::Credentials
            | UrlError::BadHost
            | UrlError::BadPort
            | UrlError::BadCharacter
            | UrlError::Fragment
            | UrlError::Dots => Self::BadLink,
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
pub fn read(answer: Result<Response, Failure>, keep: impl FnOnce(&[u8])) -> Outcome {
    let response = match answer {
        Ok(response) => response,
        Err(failure) => return Outcome::Failed(failure),
    };
    match response.status {
        OK => fresh(response, keep),
        NOT_MODIFIED => Outcome::NotModified,
        401 | 403 | 404 | 410 => Outcome::Failed(Failure::Gone),
        _ => Outcome::Failed(Failure::Server),
    }
}

fn fresh(response: Response, keep: impl FnOnce(&[u8])) -> Outcome {
    match ical::parse(&response.body) {
        Ok(feed) => {
            keep(&response.body);
            Outcome::Fresh {
                feed: Box::new(feed),
                etag: response.etag.and_then(validator),
                modified: response.modified.and_then(validator),
            }
        }
        Err(FeedError::TooLarge) => Outcome::Failed(Failure::TooLarge),
        Err(FeedError::NotACalendar) => Outcome::Failed(Failure::NotACalendar),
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
