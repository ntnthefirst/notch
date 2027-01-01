//! Sends requests to the server of an account, with its password, and goes
//! along when the server sends one on. Each address on the way is held to
//! [`Provider::trusts`] before the password goes there.

use super::provider::Provider;
use super::secret::Credential;
use crate::calendar::limits::{SYNC_STEP_MS, SYNC_TIMEOUT_SECONDS};
use crate::calendar::sync::Failure;
use crate::net::{Call, FetchError, Fetcher, HttpsUrl, REDIRECTS, Response};
use crate::platform::protect::Plain;
use crate::theme::clock::SECOND_MS;
use crate::theme::net::REDIRECTS_MAX;

/// The largest answer that is read.
pub const MAX_ANSWER_BYTES: usize = 8 * 1024 * 1024;

const XML: &str = "application/xml; charset=utf-8";
const CALENDAR: &str = "text/calendar; charset=utf-8";
const UNAUTHORIZED: u16 = 401;

/// What a change on the server is only to be made for.
#[derive(Clone, Copy, Debug)]
pub enum Only<'a> {
    /// The version with this name.
    Version(&'a str),
    /// Nothing may be there yet.
    New,
}

/// The way to the server of one account.
pub struct Door<'a> {
    fetcher: &'a dyn Fetcher,
    provider: Provider,
    server: &'a HttpsUrl,
    authorization: Plain,
}

/// An answer, and the address it came from in the end.
pub struct Answer {
    pub from: HttpsUrl,
    pub response: Response,
}

impl<'a> Door<'a> {
    pub fn new(
        fetcher: &'a dyn Fetcher,
        provider: Provider,
        server: &'a HttpsUrl,
        user: &str,
        credential: &Credential,
    ) -> Self {
        Self {
            fetcher,
            provider,
            server,
            authorization: credential.header(user),
        }
    }

    /// Asks for properties of what is at `url`, and with `deep` of what is
    /// directly in it.
    pub fn propfind(&self, url: &HttpsUrl, deep: bool, body: &str) -> Result<Answer, Failure> {
        let depth = if deep { "1" } else { "0" };
        self.xml("PROPFIND", url, depth, body)
    }

    /// Asks for a report about the calendar at `url`.
    pub fn report(&self, url: &HttpsUrl, depth: &str, body: &str) -> Result<Answer, Failure> {
        self.xml("REPORT", url, depth, body)
    }

    fn xml(
        &self,
        method: &str,
        url: &HttpsUrl,
        depth: &str,
        body: &str,
    ) -> Result<Answer, Failure> {
        let headers = [("Content-Type", XML), ("Accept", XML), ("Depth", depth)];
        self.send(method, url, &headers, body.as_bytes())
    }

    /// Puts an event at `url`.
    pub fn put(&self, url: &HttpsUrl, only: Only<'_>, event: &str) -> Result<Answer, Failure> {
        let headers = [("Content-Type", CALENDAR), condition(only)];
        self.send("PUT", url, &headers, event.as_bytes())
    }

    /// Takes away the version `etag` of the event at `url`.
    pub fn delete(&self, url: &HttpsUrl, etag: &str) -> Result<Answer, Failure> {
        self.send("DELETE", url, &[condition(Only::Version(etag))], &[])
    }

    fn send(
        &self,
        method: &str,
        url: &HttpsUrl,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<Answer, Failure> {
        let authorization = std::str::from_utf8(&self.authorization).map_err(|_| Failure::Other)?;
        let mut all = vec![("Authorization", authorization)];
        all.extend_from_slice(headers);
        let mut from = url.clone();
        for _ in 0..=REDIRECTS_MAX {
            if !self.provider.trusts(self.server, &from) {
                return Err(Failure::NotSecure);
            }
            let response = self.fetcher.call(&Call {
                method,
                url: &from,
                headers: &all,
                body,
                timeout_ms: SYNC_STEP_MS,
                total_ms: SYNC_TIMEOUT_SECONDS * SECOND_MS,
                max_bytes: MAX_ANSWER_BYTES,
            });
            let response = response.map_err(failure)?;
            if response.status == UNAUTHORIZED {
                return Err(Failure::SignIn);
            }
            if !REDIRECTS.contains(&response.status) {
                return Ok(Answer { from, response });
            }
            let to = response.location.as_deref().ok_or(Failure::Server)?;
            from = from.redirect(to).map_err(|_| Failure::NotSecure)?;
        }
        // Only a server that is set up wrongly keeps sending on.
        Err(Failure::Server)
    }
}

fn condition(only: Only<'_>) -> (&'static str, &str) {
    match only {
        Only::Version(etag) => ("If-Match", etag),
        Only::New => ("If-None-Match", "*"),
    }
}

pub(super) fn failure(error: FetchError) -> Failure {
    crate::net::FollowError::Fetch(error).into()
}
