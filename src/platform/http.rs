//! One `GET` over HTTPS, through WinHTTP.
//!
//! WinHTTP (`winhttp.dll`) is the HTTP client that ships with Windows. It
//! checks the server's certificate against the system's store and uses
//! the proxy the user set up. It never shows a window.
//!
//! The calls here block, so the caller runs them on a worker thread. Each
//! request gets a session of its own that is closed when it ends: nothing
//! is kept between two requests, not a cookie and not a connection. A
//! request sends no cookies and no credentials, also not to a proxy or a
//! server that asks for them, and it does not follow a redirect; the
//! redirect is handed back as the answer, so the caller can check where it
//! leads first. Nothing is cached either: a request that names the version
//! the caller has gets the server's own "not modified" back as the answer.

use std::ffi::c_void;
use std::net::{SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

use windows::Win32::Networking::WinHttp::{
    ERROR_WINHTTP_CANNOT_CONNECT, ERROR_WINHTTP_CONNECTION_ERROR, ERROR_WINHTTP_NAME_NOT_RESOLVED,
    ERROR_WINHTTP_SECURE_CHANNEL_ERROR, ERROR_WINHTTP_SECURE_FAILURE, ERROR_WINHTTP_TIMEOUT,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY,
    WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH, WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES,
    WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2,
    WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3, WINHTTP_OPEN_REQUEST_FLAGS,
    WINHTTP_OPTION_AUTOLOGON_POLICY, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_ETAG, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_LAST_MODIFIED, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts,
};
use windows::core::{Error, HRESULT, PCWSTR};

use crate::net::{FetchError, Fetcher, Request, Response, is_public};
use crate::theme::net::URL_MAX_CHARS;

const USER_AGENT: &str = concat!("Notch/", env!("CARGO_PKG_VERSION"));
/// The status that comes with a body worth reading.
const OK: u16 = 200;
/// How much of the answer is read in one go.
const CHUNK_BYTES: usize = 8 * 1024;
/// Room for the longest header that is handed back, in UTF-16 units with
/// the closing null. A longer `Location` is no address the app would use
/// anyway, and a longer name for a version is not worth keeping.
const HEADER_MAX_UNITS: usize = URL_MAX_CHARS + 1;

/// The fetcher that really goes out on the network.
#[derive(Clone, Copy, Debug, Default)]
pub struct WinHttpFetcher;

impl Fetcher for WinHttpFetcher {
    fn get(&self, request: &Request<'_>) -> Result<Response, FetchError> {
        let url = request.url;
        if leads_inside(url.host(), url.port()) {
            return Err(FetchError::Local);
        }
        let target = Target {
            host: url.host(),
            port: url.port(),
            path: url.target(),
            secure: true,
            proxy: true,
        };
        exchange(&target, request)
    }
}

/// Whether a server name leads to this computer or the user's own network.
/// An address was already checked when it was written down; this catches a
/// public name that points inwards. A name that cannot be looked up here
/// is left to WinHTTP, which may know a proxy that can.
///
/// WinHTTP looks the name up again for itself, so a name that changes its
/// answer in between is not caught here.
fn leads_inside(host: &str, port: u16) -> bool {
    let name = host.trim_start_matches('[').trim_end_matches(']');
    (name, port)
        .to_socket_addrs()
        .is_ok_and(|mut found| found.any(|address: SocketAddr| !is_public(address.ip())))
}

/// Where a request goes. Outside tests it is always secure and uses the
/// user's proxy settings.
struct Target<'a> {
    host: &'a str,
    port: u16,
    path: &'a str,
    secure: bool,
    proxy: bool,
}

/// A WinHTTP handle that is closed when it goes out of scope.
struct Handle(*mut c_void);

impl Handle {
    /// Takes over a handle a WinHTTP call just returned. Null means the
    /// call failed and the reason is the thread's last error.
    fn new(raw: *mut c_void) -> Result<Self, FetchError> {
        if raw.is_null() {
            Err(reason(&Error::from_win32()))
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from WinHTTP, is not null, and is closed
        // here and nowhere else.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn exchange(target: &Target<'_>, request: &Request<'_>) -> Result<Response, FetchError> {
    let deadline = Instant::now() + Duration::from_millis(request.total_ms);
    let session = open_session(target, request.timeout_ms)?;
    let host = wide(target.host);
    // SAFETY: the session is open, and `host` ends in a null and outlives
    // the call.
    let connection =
        Handle::new(unsafe { WinHttpConnect(session.0, PCWSTR(host.as_ptr()), target.port, 0) })?;
    let request_handle = open_request(&connection, target)?;

    let headers: Vec<u16> = request.headers().encode_utf16().collect();
    // SAFETY: the request is open; the headers are passed with their
    // length and there is no body.
    unsafe { WinHttpSendRequest(request_handle.0, Some(&headers), None, 0, 0, 0) }
        .map_err(|error| reason(&error))?;
    // SAFETY: the request is open and was sent; the reserved pointer must
    // be null.
    unsafe { WinHttpReceiveResponse(request_handle.0, std::ptr::null_mut()) }
        .map_err(|error| reason(&error))?;
    if Instant::now() > deadline {
        return Err(FetchError::Timeout);
    }

    let mut response = Response {
        status: status(&request_handle)?,
        location: header(&request_handle, WINHTTP_QUERY_LOCATION),
        ..Response::default()
    };
    if response.status == OK {
        response.etag = header(&request_handle, WINHTTP_QUERY_ETAG);
        response.modified = header(&request_handle, WINHTTP_QUERY_LAST_MODIFIED);
        response.body = read_body(&request_handle, request.max_bytes, deadline)?;
    }
    Ok(response)
}

fn open_session(target: &Target<'_>, timeout_ms: u32) -> Result<Handle, FetchError> {
    let agent = wide(USER_AGENT);
    let access = if target.proxy {
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
    } else {
        WINHTTP_ACCESS_TYPE_NO_PROXY
    };
    // SAFETY: `agent` ends in a null and outlives the call; the two proxy
    // names may be null for these access types.
    let session = Handle::new(unsafe {
        WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            access,
            PCWSTR::null(),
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

fn open_request(connection: &Handle, target: &Target<'_>) -> Result<Handle, FetchError> {
    let verb = wide("GET");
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

fn set_option(handle: &Handle, option: u32, value: u32) -> Result<(), FetchError> {
    // SAFETY: the handle is open, and these options take a 32-bit number,
    // passed as its four bytes.
    unsafe { WinHttpSetOption(Some(handle.0), option, Some(&value.to_ne_bytes())) }
        .map_err(|error| reason(&error))
}

fn status(request: &Handle) -> Result<u16, FetchError> {
    let mut status = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the answer was received; with the number flag the call
    // writes one 32-bit number into `status`, whose size `size` holds.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .map_err(|error| reason(&error))?;
    u16::try_from(status).map_err(|_| FetchError::Failed)
}

/// One header of the answer, such as `WINHTTP_QUERY_LOCATION`, when the
/// answer has it and it is of a sane length.
fn header(request: &Handle, which: u32) -> Option<String> {
    let mut buffer = [0_u16; HEADER_MAX_UNITS];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: the answer was received; the call writes at most `size`
    // bytes into `buffer`, which is that large, and sets `size` to the
    // bytes written, not counting the closing null.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            which,
            PCWSTR::null(),
            Some(buffer.as_mut_ptr().cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .ok()?;
    let units = (size as usize / size_of::<u16>()).min(buffer.len());
    String::from_utf16(&buffer[..units]).ok()
}

fn read_body(request: &Handle, max_bytes: usize, deadline: Instant) -> Result<Vec<u8>, FetchError> {
    let mut body = Vec::new();
    let mut chunk = [0_u8; CHUNK_BYTES];
    loop {
        // One byte past the limit is enough to know the answer is too
        // long; more is never asked for.
        let room = (max_bytes + 1).saturating_sub(body.len()).min(chunk.len());
        let mut read = 0_u32;
        // SAFETY: the answer was received; the call writes at most `room`
        // bytes into `chunk`, which is at least that large, and the count
        // into `read`.
        unsafe { WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), room as u32, &mut read) }
            .map_err(|error| reason(&error))?;
        if read == 0 {
            return Ok(body);
        }
        body.extend_from_slice(&chunk[..(read as usize).min(room)]);
        if body.len() > max_bytes {
            return Err(FetchError::TooLarge);
        }
        if Instant::now() > deadline {
            return Err(FetchError::Timeout);
        }
    }
}

/// Text as WinHTTP wants it: UTF-16 with a closing null.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// What a failed WinHTTP call means for the caller.
fn reason(error: &Error) -> FetchError {
    let code = error.code();
    let is = |codes: &[u32]| {
        codes
            .iter()
            .any(|win32| code == HRESULT::from_win32(*win32))
    };
    if is(&[ERROR_WINHTTP_TIMEOUT]) {
        FetchError::Timeout
    } else if is(&[
        ERROR_WINHTTP_NAME_NOT_RESOLVED,
        ERROR_WINHTTP_CANNOT_CONNECT,
        ERROR_WINHTTP_CONNECTION_ERROR,
    ]) {
        FetchError::Unreachable
    } else if is(&[
        ERROR_WINHTTP_SECURE_FAILURE,
        ERROR_WINHTTP_SECURE_CHANNEL_ERROR,
    ]) {
        FetchError::Insecure
    } else {
        FetchError::Failed
    }
}

#[cfg(test)]
mod online_tests;
#[cfg(test)]
mod tests;
