//! One question to a data source, and the few redirects that may follow.

use crate::json::{self, Limits, Value};
use crate::strings::{Lang, Text};
use crate::theme::widgets::{
    FETCH_TIMEOUT_MS, FETCH_TOTAL_MS, REDIRECTS_MAX, RESPONSE_MAX_BYTES, RESPONSE_MAX_DEPTH,
};

use super::url::HttpsUrl;

const OK: u16 = 200;
/// The answers that send a request on to another address.
const REDIRECTS: [u16; 5] = [301, 302, 303, 307, 308];

/// One request, as handed to a [`Fetcher`].
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub url: &'a HttpsUrl,
    /// Longest wait for each step: finding the server, connecting,
    /// sending, and every pause in the answer.
    pub timeout_ms: u32,
    /// Longest time for the whole request.
    pub total_ms: u64,
    /// Reading stops with [`FetchError::TooLarge`] past this many bytes.
    pub max_bytes: usize,
}

/// What a server answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// The `Location` header, when there is one.
    pub location: Option<String>,
    pub body: Vec<u8>,
}

/// Why a request got no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchError {
    Timeout,
    /// The answer is longer than the request allowed.
    TooLarge,
    /// The server cannot be found or does not take the connection.
    Unreachable,
    /// The server's certificate is not valid for it.
    Insecure,
    /// The server's name leads to this computer or the user's network.
    Local,
    Failed,
}

/// The one thing that touches the network.
///
/// An implementation sends a single `GET` over TLS with a certificate
/// check. It sends no cookies and no credentials, keeps none, and does not
/// follow a redirect: it hands the redirect back as the answer.
pub trait Fetcher {
    fn get(&self, request: &Request<'_>) -> Result<Response, FetchError>;
}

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

/// Asks the source at `url` for its data.
///
/// Redirects are followed here and not by the fetcher, so that every
/// address along the way passes [`HttpsUrl::redirect`] before anything is
/// sent to it.
pub fn fetch(fetcher: &dyn Fetcher, url: &HttpsUrl) -> Result<Value, SourceError> {
    let mut current = url.clone();
    for _ in 0..=REDIRECTS_MAX {
        let request = Request {
            url: &current,
            timeout_ms: FETCH_TIMEOUT_MS,
            total_ms: FETCH_TOTAL_MS,
            max_bytes: RESPONSE_MAX_BYTES,
        };
        let response = fetcher.get(&request).map_err(SourceError::Fetch)?;
        if response.status == OK {
            return read(&response.body);
        }
        if !REDIRECTS.contains(&response.status) {
            return Err(SourceError::Status(response.status));
        }
        let location = response.location.as_deref().ok_or(SourceError::Redirect)?;
        current = current
            .redirect(location)
            .map_err(|_| SourceError::Redirect)?;
    }
    Err(SourceError::TooManyRedirects)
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
pub(super) mod testing {
    //! A fetcher that answers from a script and makes no network request.

    use std::collections::VecDeque;
    use std::sync::Mutex;

    use super::*;

    pub(in crate::widgets) struct FakeFetcher {
        replies: Mutex<VecDeque<Result<Response, FetchError>>>,
        asked: Mutex<Vec<String>>,
    }

    impl FakeFetcher {
        pub(in crate::widgets) fn new(replies: Vec<Result<Response, FetchError>>) -> Self {
            Self {
                replies: Mutex::new(replies.into()),
                asked: Mutex::new(Vec::new()),
            }
        }

        /// Every address that was asked, in order.
        pub(in crate::widgets) fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }
    }

    impl Fetcher for FakeFetcher {
        fn get(&self, request: &Request<'_>) -> Result<Response, FetchError> {
            assert_eq!(request.timeout_ms, FETCH_TIMEOUT_MS);
            assert_eq!(request.total_ms, FETCH_TOTAL_MS);
            assert_eq!(request.max_bytes, RESPONSE_MAX_BYTES);
            self.asked
                .lock()
                .unwrap()
                .push(request.url.as_str().to_owned());
            let reply = self.replies.lock().unwrap().pop_front();
            reply.expect("the test asked more often than it scripted")
        }
    }

    pub(in crate::widgets) fn ok(body: &str) -> Result<Response, FetchError> {
        Ok(Response {
            status: OK,
            location: None,
            body: body.as_bytes().to_vec(),
        })
    }

    pub(in crate::widgets) fn status(status: u16) -> Result<Response, FetchError> {
        Ok(Response {
            status,
            location: None,
            body: b"ignored".to_vec(),
        })
    }

    pub(in crate::widgets) fn moved(status: u16, to: &str) -> Result<Response, FetchError> {
        Ok(Response {
            status,
            location: Some(to.to_owned()),
            body: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests;
