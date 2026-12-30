//! One question to a data source, and what its answer has to be.

use crate::json::{self, Limits, Value};
use crate::net::{FetchError, Fetcher, FollowError, HttpsUrl, Request, follow};
use crate::strings::{Lang, Text};
use crate::theme::widgets::{
    FETCH_TIMEOUT_MS, FETCH_TOTAL_MS, RESPONSE_MAX_BYTES, RESPONSE_MAX_DEPTH,
};

const OK: u16 = 200;
const ACCEPT: &str = "application/json";

/// Why a data source gave no data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceError {
    Fetch(FetchError),
    /// The server answered with this status instead of 200.
    Status(u16),
    /// A redirect without an address, or to one the app will not use.
    Redirect,
    TooManyRedirects,
    NotJson,
}

impl SourceError {
    /// A short sentence for the user.
    pub fn sentence(&self, lang: Lang) -> String {
        let text = match self {
            Self::Fetch(FetchError::Timeout) => Text::SourceTimeout,
            Self::Fetch(FetchError::TooLarge) => Text::SourceTooLarge,
            Self::Fetch(FetchError::Unreachable) => Text::SourceUnreachable,
            Self::Fetch(FetchError::Insecure) => Text::SourceInsecure,
            Self::Fetch(FetchError::Local) => Text::SourceLocal,
            Self::Fetch(FetchError::Failed) => Text::SourceFailed,
            Self::Status(status) => {
                return format!("{} {status}", Text::SourceStatus.get(lang));
            }
            Self::Redirect => Text::SourceRedirect,
            Self::TooManyRedirects => Text::SourceTooManyRedirects,
            Self::NotJson => Text::SourceNotJson,
        };
        text.get(lang).to_owned()
    }
}

impl From<FollowError> for SourceError {
    fn from(error: FollowError) -> Self {
        match error {
            FollowError::Fetch(error) => Self::Fetch(error),
            FollowError::Redirect => Self::Redirect,
            FollowError::TooManyRedirects => Self::TooManyRedirects,
        }
    }
}

/// Asks the source at `url` for its data. The answer has to be JSON within
/// the limits of a widget, from the address itself or from one it was sent
/// on to.
pub fn fetch(fetcher: &dyn Fetcher, url: &HttpsUrl) -> Result<Value, SourceError> {
    // A source is asked for all of its data every time. Nothing of an
    // earlier answer is kept to compare a version with.
    let request = Request {
        url,
        accept: ACCEPT,
        etag: None,
        modified: None,
        timeout_ms: FETCH_TIMEOUT_MS,
        total_ms: FETCH_TOTAL_MS,
        max_bytes: RESPONSE_MAX_BYTES,
    };
    let response = follow(fetcher, &request)?;
    if response.status == OK {
        read(&response.body)
    } else {
        Err(SourceError::Status(response.status))
    }
}

fn read(body: &[u8]) -> Result<Value, SourceError> {
    // A fetcher stops reading at the limit; this holds for one that did not.
    if body.len() > RESPONSE_MAX_BYTES {
        return Err(SourceError::Fetch(FetchError::TooLarge));
    }
    let limits = Limits {
        max_bytes: RESPONSE_MAX_BYTES,
        max_depth: RESPONSE_MAX_DEPTH,
    };
    std::str::from_utf8(body)
        .ok()
        .and_then(|text| json::parse_with(text, limits).ok())
        .ok_or(SourceError::NotJson)
}

#[cfg(test)]
mod tests;
