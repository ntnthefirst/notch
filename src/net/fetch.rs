//! One request to a server, and the few redirects that may follow.

use std::fmt;
use std::sync::Arc;

use crate::theme::net::{CALL_HEADER_MAX_CHARS, HEADER_VALUE_MAX_CHARS, REDIRECTS_MAX};

use super::url::HttpsUrl;

/// The answers that send a request on to another address.
pub(crate) const REDIRECTS: [u16; 5] = [301, 302, 303, 307, 308];

/// One request, as handed to a [`Fetcher`].
#[derive(Clone, Copy)]
pub struct Request<'a> {
    pub url: &'a HttpsUrl,
    /// The kind of answer that is wanted, for the `Accept` header.
    pub accept: &'a str,
    /// What the server called the version it sent last time. They go back
    /// as `If-None-Match` and `If-Modified-Since`, so a server whose data
    /// did not change can say so with a 304 instead of sending it again.
    pub etag: Option<&'a str>,
    pub modified: Option<&'a str>,
    /// Longest wait for each step: finding the server, connecting,
    /// sending, and every pause in the answer.
    pub timeout_ms: u32,
    /// Longest time for the whole request.
    pub total_ms: u64,
    /// Reading stops with [`FetchError::TooLarge`] past this many bytes.
    pub max_bytes: usize,
}

impl Request<'_> {
    /// The header lines this request adds to those every request has, each
    /// closed with a line end. A value that is not plain text on one line
    /// is left out: it could start a header of its own.
    pub fn headers(&self) -> String {
        let named = [
            ("Accept", Some(self.accept)),
            ("If-None-Match", self.etag),
            ("If-Modified-Since", self.modified),
        ];
        let mut lines = String::new();
        for (name, value) in named {
            if let Some(value) = value.filter(|value| is_header_value(value)) {
                lines.push_str(&format!("{name}: {value}\r\n"));
            }
        }
        lines
    }
}

/// Without the address and the versions. An address can be a secret, such
/// as the link of a private calendar.
impl fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("accept", &self.accept)
            .field(
                "conditional",
                &(self.etag.is_some() || self.modified.is_some()),
            )
            .field("timeout_ms", &self.timeout_ms)
            .field("total_ms", &self.total_ms)
            .field("max_bytes", &self.max_bytes)
            .finish_non_exhaustive()
    }
}

/// A request with a method, headers and a body of its own, for a server
/// the user has an account with.
#[derive(Clone, Copy)]
pub struct Call<'a> {
    pub method: &'a str,
    pub url: &'a HttpsUrl,
    /// Name and value. One of them can hold a password.
    pub headers: &'a [(&'a str, &'a str)],
    pub body: &'a [u8],
    /// As in [`Request`].
    pub timeout_ms: u32,
    pub total_ms: u64,
    pub max_bytes: usize,
}

impl Call<'_> {
    /// The header lines, each closed with a line end. `None` when one of
    /// them is not plain text on one line: leaving out a condition would
    /// turn a careful change into one that overwrites.
    pub fn header_lines(&self) -> Option<String> {
        let room = self
            .headers
            .iter()
            .map(|(name, value)| name.len() + value.len() + 4);
        // Made in one go: a text that grows leaves copies of a password.
        let mut lines = String::with_capacity(room.sum());
        for (name, value) in self.headers {
            let plain = value.bytes().all(|b| b == b' ' || b.is_ascii_graphic());
            if value.is_empty() || value.len() > CALL_HEADER_MAX_CHARS || !plain {
                return None;
            }
            for part in [name, ": ", value, "\r\n"] {
                lines.push_str(part);
            }
        }
        Some(lines)
    }
}

/// Without the address, the headers and the body.
impl fmt::Debug for Call<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Call")
            .field("method", &self.method)
            .field("bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

/// Visible ASCII, with spaces only inside it, and not too long.
fn is_header_value(value: &str) -> bool {
    let plain = value.bytes().all(|b| b == b' ' || b.is_ascii_graphic());
    let fits = !value.is_empty() && value.len() <= HEADER_VALUE_MAX_CHARS;
    plain && fits && value.trim() == value
}

/// What a server answered.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// The `Location` header, when there is one.
    pub location: Option<String>,
    /// The `ETag` and `Last-Modified` headers of an answer with a body:
    /// what the server calls the version it sent.
    pub etag: Option<String>,
    pub modified: Option<String>,
    pub body: Vec<u8>,
}

/// The status and the size only. The body is somebody's data, and where a
/// redirect leads can be as much of a secret as the address that was asked.
impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("bytes", &self.body.len())
            .finish_non_exhaustive()
    }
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
/// An implementation sends a single request over TLS with a certificate
/// check. It sends no cookies, keeps none, and does not follow a redirect:
/// it hands the redirect back as the answer. Credentials go out only in the
/// headers of a [`Call`], which whoever has an account with a server makes.
pub trait Fetcher {
    fn get(&self, request: &Request<'_>) -> Result<Response, FetchError>;

    /// Sends something else than a plain `GET`. A fetcher that only reads
    /// refuses.
    fn call(&self, call: &Call<'_>) -> Result<Response, FetchError> {
        let _ = call;
        Err(FetchError::Failed)
    }

    /// As [`get`](Fetcher::get), for an answer that is too large to hold in
    /// memory: the body of a 200 goes to `take` piece by piece and is not
    /// in the response. When `take` gives back `false` the rest is not
    /// read and the request has failed. A fetcher without this refuses.
    fn download(
        &self,
        request: &Request<'_>,
        take: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<Response, FetchError> {
        let _ = (request, take);
        Err(FetchError::Failed)
    }
}

/// Shared by whoever needs the network: the calendar and the widgets each
/// have a thread that asks.
impl<T: Fetcher + ?Sized> Fetcher for Arc<T> {
    fn get(&self, request: &Request<'_>) -> Result<Response, FetchError> {
        (**self).get(request)
    }

    fn call(&self, call: &Call<'_>) -> Result<Response, FetchError> {
        (**self).call(call)
    }

    fn download(
        &self,
        request: &Request<'_>,
        take: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<Response, FetchError> {
        (**self).download(request, take)
    }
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
    follow_among(first, &|_| true, &mut |request| fetcher.get(request))
}

/// As [`follow`], for addresses that `known` agrees with and no others,
/// the first one included. `send` makes each of the requests.
pub fn follow_among(
    first: &Request<'_>,
    known: &dyn Fn(&HttpsUrl) -> bool,
    send: &mut dyn FnMut(&Request<'_>) -> Result<Response, FetchError>,
) -> Result<Response, FollowError> {
    let mut current = first.url.clone();
    for _ in 0..=REDIRECTS_MAX {
        if !known(&current) {
            return Err(FollowError::Redirect);
        }
        let request = Request {
            url: &current,
            ..*first
        };
        let response = send(&request)?;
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
