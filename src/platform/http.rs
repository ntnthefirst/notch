//! One request over HTTPS, through WinHTTP.
//!
//! WinHTTP (`winhttp.dll`) is the HTTP client that ships with Windows. It
//! checks the server's certificate against the system's store and uses
//! the proxy the user set up. It never shows a window.
//!
//! The calls here block, so the caller runs them on a worker thread. Each
//! request gets a session of its own that is closed when it ends: nothing
//! is kept between two requests, not a cookie and not a connection. A
//! request sends no cookies, and no credentials but those a [`Call`] has in
//! its headers, also not to a proxy or a server that asks for them, and it
//! does not follow a redirect; the
//! redirect is handed back as the answer, so the caller can check where it
//! leads first. Nothing is cached either: a request that names the version
//! the caller has gets the server's own "not modified" back as the answer.
//!
//! An answer is only taken from a server on the public internet. The name
//! in an address is looked up before anything is sent, and the address the
//! connection really went to is checked before anything of the answer is
//! read; [`peer`] says why it takes both.

mod answer;
mod handle;
mod peer;

#[cfg(test)]
mod online_tests;
#[cfg(test)]
mod peer_tests;
#[cfg(test)]
mod tests;

use std::net::{SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH,
    WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES, WINHTTP_DISABLE_REDIRECTS,
    WINHTTP_FLAG_SECURE, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
    WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_AUTOLOGON_POLICY, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_ETAG, WINHTTP_QUERY_LAST_MODIFIED,
    WINHTTP_QUERY_LOCATION, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSetTimeouts,
};
#[cfg(test)]
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_NAMED_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY,
};
use windows::core::PCWSTR;

use self::answer::{header, status};
use self::handle::{Handle, reason, set_option, wide};
use self::peer::{Peers, Watched};
use super::protect::Plain;
use crate::net::{Call, FetchError, Fetcher, HttpsUrl, Request, Response, is_public};

const USER_AGENT: &str = concat!("Notch/", env!("CARGO_PKG_VERSION"));
/// The status that comes with a body worth reading.
const OK: u16 = 200;
/// The statuses that come with one in answer to a [`Call`].
const SUCCESS: std::ops::Range<u16> = 200..300;
/// How much of the answer is read in one go.
const CHUNK_BYTES: usize = 8 * 1024;

/// The fetcher that really goes out on the network.
#[derive(Clone, Copy, Debug, Default)]
pub struct WinHttpFetcher;

impl Fetcher for WinHttpFetcher {
    fn get(&self, request: &Request<'_>) -> Result<Response, FetchError> {
        exchange(&Target::of(request.url)?, request)
    }

    fn call(&self, call: &Call<'_>) -> Result<Response, FetchError> {
        place(&Target::of(call.url)?, call)
    }

    fn download(
        &self,
        request: &Request<'_>,
        take: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<Response, FetchError> {
        pass_on(&Target::of(request.url)?, request, take)
    }
}

/// Whether a server name leads to this computer or the user's own network.
/// An address was already checked when it was written down; this catches a
/// public name that points inwards, before anything is sent to it. A name
/// that cannot be looked up here is left to WinHTTP, which may know a proxy
/// that can.
///
/// WinHTTP looks the name up again for itself, so this is the early check
/// and not the last one: [`Watched::reached`] looks at the connection.
fn leads_inside(host: &str, port: u16) -> bool {
    let name = host.trim_start_matches('[').trim_end_matches(']');
    (name, port)
        .to_socket_addrs()
        .is_ok_and(|mut found| found.any(|address: SocketAddr| !is_public(address.ip())))
}

/// How a request gets out.
enum Way {
    /// As the user's settings say: straight to the server, or through
    /// their proxy. The only way outside tests.
    System,
    /// Straight to the server, whatever the settings say.
    #[cfg(test)]
    Direct,
    /// Through the proxy at this `name:port`.
    #[cfg(test)]
    Through(String),
}

/// Where a request goes. Outside tests it is always secure, uses the
/// user's proxy settings and ends on the public internet.
struct Target<'a> {
    host: &'a str,
    port: u16,
    path: &'a str,
    secure: bool,
    way: Way,
    peers: Peers,
}

impl<'a> Target<'a> {
    /// The way to an address, unless that leads to the user's own network.
    fn of(url: &'a HttpsUrl) -> Result<Self, FetchError> {
        if leads_inside(url.host(), url.port()) {
            return Err(FetchError::Local);
        }
        Ok(Self {
            host: url.host(),
            port: url.port(),
            path: url.target(),
            secure: true,
            way: Way::System,
            peers: Peers::Public,
        })
    }
}

/// What goes to the server, and how much may come back.
struct Sent<'a> {
    method: &'a str,
    headers: &'a str,
    body: &'a [u8],
    timeout_ms: u32,
    total_ms: u64,
    max_bytes: usize,
}

fn exchange(target: &Target<'_>, request: &Request<'_>) -> Result<Response, FetchError> {
    let mut body = Vec::new();
    let mut response = pass_on(target, request, &mut |piece| {
        body.extend_from_slice(piece);
        true
    })?;
    response.body = body;
    Ok(response)
}

/// As [`exchange`], with the body handed over while it comes in.
fn pass_on(
    target: &Target<'_>,
    request: &Request<'_>,
    take: &mut dyn FnMut(&[u8]) -> bool,
) -> Result<Response, FetchError> {
    let sent = Sent {
        method: "GET",
        headers: &request.headers(),
        body: &[],
        timeout_ms: request.timeout_ms,
        total_ms: request.total_ms,
        max_bytes: request.max_bytes,
    };
    converse(target, &sent, |status| status == OK, take)
}

/// As [`exchange`], for a request that can hold a password: the copy of
/// its headers that is made here is wiped.
fn place(target: &Target<'_>, call: &Call<'_>) -> Result<Response, FetchError> {
    let headers = call.header_lines().ok_or(FetchError::Failed)?;
    let headers = Plain::from(headers.into_bytes());
    let sent = Sent {
        method: call.method,
        headers: std::str::from_utf8(&headers).map_err(|_| FetchError::Failed)?,
        body: call.body,
        timeout_ms: call.timeout_ms,
        total_ms: call.total_ms,
        max_bytes: call.max_bytes,
    };
    let mut body = Vec::new();
    let reads = |status| SUCCESS.contains(&status);
    let mut response = converse(target, &sent, reads, &mut |piece| {
        body.extend_from_slice(piece);
        true
    })?;
    response.body = body;
    Ok(response)
}

/// Sends a request and reads its answer. The body goes to `take` when
/// `reads` says the status comes with one worth reading.
fn converse(
    target: &Target<'_>,
    request: &Sent<'_>,
    reads: impl Fn(u16) -> bool,
    take: &mut dyn FnMut(&[u8]) -> bool,
) -> Result<Response, FetchError> {
    let deadline = Instant::now() + Duration::from_millis(request.total_ms);
    let session = open_session(target, request.timeout_ms)?;
    let host = wide(target.host);
    // SAFETY: the session is open, and `host` ends in a null and outlives
    // the call.
    let connection =
        Handle::new(unsafe { WinHttpConnect(session.0, PCWSTR(host.as_ptr()), target.port, 0) })?;
    let watched = Watched::new(open_request(&connection, target, request.method)?);
    watched.send(request.headers, request.body)?;
    let handle = watched.handle();
    // SAFETY: the request is open and was sent; the reserved pointer must
    // be null.
    unsafe { WinHttpReceiveResponse(handle.0, std::ptr::null_mut()) }
        .map_err(|error| reason(&error))?;
    if Instant::now() > deadline {
        return Err(FetchError::Timeout);
    }
    // The connection stands and nothing of the answer was looked at yet.
    if !watched.reached(target.host, target.peers) {
        return Err(FetchError::Local);
    }

    let mut response = Response {
        status: status(handle)?,
        location: header(handle, WINHTTP_QUERY_LOCATION),
        ..Response::default()
    };
    if reads(response.status) {
        response.etag = header(handle, WINHTTP_QUERY_ETAG);
        response.modified = header(handle, WINHTTP_QUERY_LAST_MODIFIED);
        read_body(handle, request.max_bytes, deadline, take)?;
    }
    Ok(response)
}

fn open_session(target: &Target<'_>, timeout_ms: u32) -> Result<Handle, FetchError> {
    let agent = wide(USER_AGENT);
    let (access, proxy): (_, Option<Vec<u16>>) = match &target.way {
        Way::System => (WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None),
        #[cfg(test)]
        Way::Direct => (WINHTTP_ACCESS_TYPE_NO_PROXY, None),
        #[cfg(test)]
        Way::Through(proxy) => (WINHTTP_ACCESS_TYPE_NAMED_PROXY, Some(wide(proxy))),
    };
    let proxy_name = proxy
        .as_ref()
        .map_or(PCWSTR::null(), |name| PCWSTR(name.as_ptr()));
    // SAFETY: `agent` and a proxy name end in a null and outlive the call.
    // The proxy name is null where the access type names none, and the
    // list of servers to reach without the proxy may always be null.
    let session = Handle::new(unsafe {
        WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            access,
            proxy_name,
            PCWSTR::null(),
            0,
        )
    })?;
    let timeout = i32::try_from(timeout_ms).unwrap_or(i32::MAX);
    // SAFETY: the session is open; the call only stores four numbers.
    unsafe { WinHttpSetTimeouts(session.0, timeout, timeout, timeout, timeout) }
        .map_err(|error| reason(&error))?;
    if target.secure {
        // Nothing older than TLS 1.2. A Windows that does not know 1.3
        // yet refuses the pair, and then 1.2 alone it is.
        let modern = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
        if set_option(&session, WINHTTP_OPTION_SECURE_PROTOCOLS, modern).is_err() {
            let only = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2;
            set_option(&session, WINHTTP_OPTION_SECURE_PROTOCOLS, only)?;
        }
    }
    Ok(session)
}

fn open_request(
    connection: &Handle,
    target: &Target<'_>,
    method: &str,
) -> Result<Handle, FetchError> {
    let verb = wide(method);
    let path = wide(target.path);
    let flags = if target.secure {
        WINHTTP_FLAG_SECURE
    } else {
        WINHTTP_OPEN_REQUEST_FLAGS(0)
    };
    // SAFETY: the connection is open; `verb` and `path` end in a null and
    // outlive the call; null for the version, the referrer and the accept
    // types asks for the defaults.
    let request = Handle::new(unsafe {
        WinHttpOpenRequest(
            connection.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        )
    })?;
    let off = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_REDIRECTS;
    set_option(&request, WINHTTP_OPTION_DISABLE_FEATURE, off)?;
    // Never answer a server that asks who the user is with the user's
    // Windows sign-in.
    let never = WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH;
    set_option(&request, WINHTTP_OPTION_AUTOLOGON_POLICY, never)?;
    Ok(request)
}

/// Hands the body to `take`, piece by piece, for as long as that wants it.
fn read_body(
    request: &Handle,
    max_bytes: usize,
    deadline: Instant,
    take: &mut dyn FnMut(&[u8]) -> bool,
) -> Result<(), FetchError> {
    let mut so_far = 0;
    let mut chunk = [0_u8; CHUNK_BYTES];
    loop {
        // One byte past the limit is enough to know the answer is too
        // long; more is never asked for.
        let room = (max_bytes + 1).saturating_sub(so_far).min(chunk.len());
        let mut read = 0_u32;
        // SAFETY: the answer was received; the call writes at most `room`
        // bytes into `chunk`, which is at least that large, and the count
        // into `read`.
        unsafe { WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), room as u32, &mut read) }
            .map_err(|error| reason(&error))?;
        if read == 0 {
            return Ok(());
        }
        let piece = &chunk[..(read as usize).min(room)];
        so_far += piece.len();
        if so_far > max_bytes {
            return Err(FetchError::TooLarge);
        }
        if !take(piece) {
            return Err(FetchError::Failed);
        }
        if Instant::now() > deadline {
            return Err(FetchError::Timeout);
        }
    }
}
