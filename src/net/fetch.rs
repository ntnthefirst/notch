//! One request to a server, and the few redirects that may follow.

use crate::theme::net::REDIRECTS_MAX;

use super::url::HttpsUrl;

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

/// Why following a request to its answer came to nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowError {
    Fetch(FetchError),
    /// A redirect without an address, or to one the app will not use.
    Redirect,
    TooManyRedirects,
}

impl From<FetchError> for FollowError {
    fn from(error: FetchError) -> Self {
        Self::Fetch(error)
    }
}

/// Sends `first` and gives the answer that is not a redirect.
///
/// Redirects are followed here and not by the fetcher, so that every
/// address along the way passes [`HttpsUrl::redirect`] before anything is
/// sent to it. Each request along the way has the limits of the first.
pub fn follow(fetcher: &dyn Fetcher, first: &Request<'_>) -> Result<Response, FollowError> {
    let mut current = first.url.clone();
    for _ in 0..=REDIRECTS_MAX {
        let request = Request {
            url: &current,
            ..*first
        };
        let response = fetcher.get(&request)?;
        if !REDIRECTS.contains(&response.status) {
            return Ok(response);
        }
        let location = response.location.as_deref().ok_or(FollowError::Redirect)?;
        current = current
            .redirect(location)
            .map_err(|_| FollowError::Redirect)?;
    }
    Err(FollowError::TooManyRedirects)
}

#[cfg(test)]
mod tests;
