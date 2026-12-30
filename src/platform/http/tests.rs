//! These tests talk to a listener on 127.0.0.1 over plain HTTP, without a
//! proxy. Nothing leaves this computer.
//!
//! No test depends on how fast the computer is. Where an answer must
//! come, the limits only end a test that would hang. Where no second
//! request may come, a marker request shows that none came; nothing waits
//! to see whether one still arrives.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use super::*;
use crate::net::{HttpsUrl, Purpose};

/// Limits that no answer on this computer comes near, however busy it is.
const PATIENT_STEP_MS: u32 = 60_000;
const PATIENT_TOTAL_MS: u64 = 120_000;

/// A server that answers each connection with the next of `answers` and
/// reports the request it got. It stops after the last answer.
fn serve(answers: Vec<Vec<u8>>) -> (u16, Receiver<String>) {
    serve_with(|_| answers)
}

/// Like [`serve`], for answers that name the port of the server itself.
fn serve_with(answers: impl FnOnce(u16) -> Vec<Vec<u8>>) -> (u16, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let answers = answers(port);
    let (seen, requests) = mpsc::channel();
    thread::spawn(move || {
        for answer in answers {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let request = read_request(&mut stream);
            let _ = stream.write_all(&answer);
            let _ = seen.send(request);
        }
    });
    (port, requests)
}

fn read_request(stream: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut byte = [0_u8; 1];
    while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|read| read == 1) {
        request.push(byte[0]);
    }
    String::from_utf8_lossy(&request).into_owned()
}

fn answer(head: &str, body: &[u8]) -> Vec<u8> {
    let mut answer = format!(
        "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    answer.extend_from_slice(body);
    answer
}

/// One exchange with the server on `port`, for an answer that must come.
fn get(port: u16, path: &str, max_bytes: usize) -> Result<Response, FetchError> {
    get_within(port, path, max_bytes, PATIENT_STEP_MS)
}

/// One exchange in which every step may take `timeout_ms`.
fn get_within(
    port: u16,
    path: &str,
    max_bytes: usize,
    timeout_ms: u32,
) -> Result<Response, FetchError> {
    let ask = Ask {
        max_bytes,
        timeout_ms,
        ..Ask::default()
    };
    get_asking(port, path, &ask)
}

/// What a test asks for besides the address.
struct Ask<'a> {
    accept: &'a str,
    etag: Option<&'a str>,
    modified: Option<&'a str>,
    max_bytes: usize,
    timeout_ms: u32,
}

impl Default for Ask<'_> {
    fn default() -> Self {
        Self {
            accept: "application/json",
            etag: None,
            modified: None,
            max_bytes: 1024,
            timeout_ms: PATIENT_STEP_MS,
        }
    }
}

fn get_asking(port: u16, path: &str, ask: &Ask<'_>) -> Result<Response, FetchError> {
    // The address in the request is not used by `exchange`; it only has
    // to be a valid one.
    let url = HttpsUrl::parse("https://example.com/", Purpose::Source).unwrap();
    let request = Request {
        url: &url,
        accept: ask.accept,
        etag: ask.etag,
        modified: ask.modified,
        timeout_ms: ask.timeout_ms,
        total_ms: PATIENT_TOTAL_MS,
        max_bytes: ask.max_bytes,
    };
    let target = Target {
        host: "127.0.0.1",
        port,
        path,
        secure: false,
        proxy: false,
    };
    exchange(&target, &request)
}

#[test]
fn a_get_returns_the_status_and_the_body() {
    let (port, requests) = serve(vec![answer("200 OK", br#"{"stars":42}"#)]);
    let response = get(port, "/repos/a/b?x=1", 1024).unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.body, br#"{"stars":42}"#);
    assert_eq!(response.location, None);

    let request = requests.recv().unwrap();
    assert!(
        request.starts_with("GET /repos/a/b?x=1 HTTP/1.1\r\n"),
        "{request}"
    );
    assert!(
        request.contains("Accept: application/json\r\n"),
        "{request}"
    );
    assert!(
        request.contains(&format!("User-Agent: {USER_AGENT}\r\n")),
        "{request}"
    );
    let lower = request.to_ascii_lowercase();
    assert!(!lower.contains("cookie"), "{request}");
    assert!(!lower.contains("authorization"), "{request}");
    assert!(!lower.contains("referer"), "{request}");
}

#[test]
fn a_request_names_the_version_it_has_and_hears_that_nothing_changed() {
    let (port, requests) = serve(vec![answer("304 Not Modified\r\nETag: \"v1\"", b"")]);
    let ask = Ask {
        accept: "text/calendar",
        etag: Some("\"v1\""),
        modified: Some("Wed, 04 Mar 2026 08:00:00 GMT"),
        ..Ask::default()
    };
    let response = get_asking(port, "/basic.ics", &ask).unwrap();
    assert_eq!(response.status, 304);
    assert!(response.body.is_empty());
    // The names of a version come with a body, which this answer lacks.
    assert_eq!((response.etag, response.modified), (None, None));

    let request = requests.recv().unwrap();
    assert!(
        request.starts_with("GET /basic.ics HTTP/1.1\r\n"),
        "{request}"
    );
    for line in [
        "Accept: text/calendar\r\n",
        "If-None-Match: \"v1\"\r\n",
        "If-Modified-Since: Wed, 04 Mar 2026 08:00:00 GMT\r\n",
    ] {
        assert!(request.contains(line), "{request}");
    }
    assert!(!request.contains("application/json"), "{request}");
}

#[test]
fn an_answer_comes_with_what_the_server_calls_its_version() {
    let head = "200 OK\r\nETag: W/\"v 2\"\r\nLast-Modified: Thu, 05 Mar 2026 09:30:00 GMT";
    let (port, requests) = serve(vec![
        answer(head, b"BEGIN:VCALENDAR"),
        answer("200 OK", b"{}"),
    ]);
    let response = get(port, "/basic.ics", 1024).unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"BEGIN:VCALENDAR");
    assert_eq!(response.etag.as_deref(), Some("W/\"v 2\""));
    assert_eq!(
        response.modified.as_deref(),
        Some("Thu, 05 Mar 2026 09:30:00 GMT")
    );
    // A first request has no version to name.
    let request = requests.recv().unwrap().to_ascii_lowercase();
    assert!(!request.contains("if-none-match"), "{request}");
    assert!(!request.contains("if-modified-since"), "{request}");

    // And a server that names none hands none back.
    let response = get(port, "/data", 1024).unwrap();
    assert_eq!((response.etag, response.modified), (None, None));
}

#[test]
fn a_redirect_is_handed_back_and_not_followed() {
    // The redirect leads back to this server, over plain HTTP like the
    // request: the kind WinHTTP follows by itself when it is allowed to.
    let (port, requests) = serve_with(|port| {
        let moved = format!("302 Found\r\nLocation: http://127.0.0.1:{port}/next");
        vec![answer(&moved, b"gone"), answer("200 OK", b"marker")]
    });
    let response = get(port, "/old", 1024).unwrap();
    assert_eq!(response.status, 302);
    assert_eq!(
        response.location,
        Some(format!("http://127.0.0.1:{port}/next"))
    );
    assert!(response.body.is_empty());

    // The exchange is over. Had it followed the redirect, the second
    // answer would be gone and `/next` the second request the server saw.
    assert_eq!(get(port, "/marker", 1024).unwrap().body, b"marker");
    assert!(requests.recv().unwrap().starts_with("GET /old "));
    let second = requests.recv().unwrap();
    assert!(second.starts_with("GET /marker "), "{second}");
}

#[test]
fn cookies_are_not_kept_or_sent() {
    let first = answer("200 OK\r\nSet-Cookie: session=secret; Path=/", b"{}");
    let (port, requests) = serve(vec![first, answer("200 OK", b"{}")]);
    assert_eq!(get(port, "/one", 1024).unwrap().status, 200);
    assert_eq!(get(port, "/two", 1024).unwrap().status, 200);
    requests.recv().unwrap();
    let second = requests.recv().unwrap();
    assert!(second.starts_with("GET /two "), "{second}");
    assert!(!second.to_ascii_lowercase().contains("cookie"), "{second}");
}

#[test]
fn a_server_that_asks_for_credentials_gets_none() {
    let ask = "401 Unauthorized\r\nWWW-Authenticate: Negotiate\r\nWWW-Authenticate: NTLM\r\n\
               WWW-Authenticate: Basic realm=\"x\"";
    let (port, requests) = serve(vec![answer(ask, b"no"), answer("200 OK", b"marker")]);
    let response = get(port, "/private", 1024).unwrap();
    assert_eq!(response.status, 401);
    assert!(response.body.is_empty());

    // The exchange is over. Had it asked again with the user's sign-in,
    // the second answer would be gone and `/private` asked for twice.
    assert_eq!(get(port, "/marker", 1024).unwrap().body, b"marker");
    let first = requests.recv().unwrap();
    assert!(first.starts_with("GET /private "), "{first}");
    assert!(
        !first.to_ascii_lowercase().contains("authorization"),
        "{first}"
    );
    let second = requests.recv().unwrap();
    assert!(second.starts_with("GET /marker "), "{second}");
}

#[test]
fn an_answer_that_is_too_long_is_cut_off() {
    let body = vec![b'x'; 100_000];
    let (port, _requests) = serve(vec![answer("200 OK", &body)]);
    assert_eq!(get(port, "/big", 4096), Err(FetchError::TooLarge));

    let (port, _requests) = serve(vec![answer("200 OK", &body[..4096])]);
    assert_eq!(get(port, "/fits", 4096).unwrap().body.len(), 4096);

    let (port, _requests) = serve(vec![answer("200 OK", &body[..4097])]);
    assert_eq!(get(port, "/one-more", 4096), Err(FetchError::TooLarge));
}

#[test]
fn a_server_that_says_nothing_times_out() {
    // A listener that is never asked for its connections: Windows takes
    // the connection and the request for it, and no answer ever comes.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = silent.local_addr().unwrap().port();
    // The wait is what is tested, so a short one is asked for; WinHTTP
    // takes a few seconds to act on it. On a slow computer it only lasts
    // longer: the outcome is the same.
    assert_eq!(get_within(port, "/", 1024, 300), Err(FetchError::Timeout));
    drop(silent);
}

#[test]
fn a_port_nobody_listens_on_is_unreachable() {
    // The near end of a connection is a port that is taken, so no other
    // test is handed it meanwhile, and that nobody listens on.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let taken = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let port = taken.local_addr().unwrap().port();
    assert_eq!(get(port, "/", 1024), Err(FetchError::Unreachable));
    drop((taken, listener));
}

#[test]
fn a_name_that_leads_inside_is_refused_before_anything_is_sent() {
    for host in [
        "127.0.0.1",
        "[::1]",
        "localhost",
        "10.1.2.3",
        "192.168.0.10",
        "169.254.169.254",
    ] {
        assert!(leads_inside(host, 443), "{host}");
    }
    // An address on the public internet passes; nothing is looked up for
    // an address, so this sends nothing.
    assert!(!leads_inside("93.184.216.34", 443));
    assert!(!leads_inside("[2606:2800:220:1:248:1893:25c8:1946]", 443));
}

#[test]
fn errors_from_windows_become_reasons() {
    let from = |code: u32| reason(&Error::from_hresult(HRESULT::from_win32(code)));
    assert_eq!(from(ERROR_WINHTTP_TIMEOUT), FetchError::Timeout);
    assert_eq!(
        from(ERROR_WINHTTP_NAME_NOT_RESOLVED),
        FetchError::Unreachable
    );
    assert_eq!(from(ERROR_WINHTTP_CANNOT_CONNECT), FetchError::Unreachable);
    assert_eq!(
        from(ERROR_WINHTTP_CONNECTION_ERROR),
        FetchError::Unreachable
    );
    assert_eq!(from(ERROR_WINHTTP_SECURE_FAILURE), FetchError::Insecure);
    assert_eq!(
        from(ERROR_WINHTTP_SECURE_CHANNEL_ERROR),
        FetchError::Insecure
    );
    assert_eq!(from(5), FetchError::Failed);
}

#[test]
fn text_for_windows_ends_in_a_null() {
    assert_eq!(wide("GET"), [71, 69, 84, 0]);
    assert_eq!(wide(""), [0]);
}
