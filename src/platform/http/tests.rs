//! These tests talk to a listener on 127.0.0.1 over plain HTTP, without a
//! proxy. Nothing leaves this computer.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use super::*;
use crate::widgets::source::{HttpsUrl, Purpose};

/// A server that answers each connection with the next of `answers` and
/// reports the request it got. It stops after the last answer.
fn serve(answers: Vec<Vec<u8>>) -> (u16, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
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

fn get(port: u16, path: &str, max_bytes: usize) -> Result<Response, FetchError> {
    // The address in the request is not used by `exchange`; it only has
    // to be a valid one.
    let url = HttpsUrl::parse("https://example.com/", Purpose::Source).unwrap();
    let request = Request {
        url: &url,
        timeout_ms: 2_000,
        total_ms: 4_000,
        max_bytes,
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
fn a_redirect_is_handed_back_and_not_followed() {
    let moved = answer("302 Found\r\nLocation: https://example.org/next", b"gone");
    // A second answer nobody may ask for.
    let (port, requests) = serve(vec![moved, answer("200 OK", b"followed")]);
    let response = get(port, "/old", 1024).unwrap();
    assert_eq!(response.status, 302);
    assert_eq!(
        response.location.as_deref(),
        Some("https://example.org/next")
    );
    assert!(response.body.is_empty());
    assert!(requests.recv().unwrap().starts_with("GET /old "));
    assert!(
        requests.recv_timeout(Duration::from_millis(300)).is_err(),
        "the redirect was followed"
    );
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
    let (port, requests) = serve(vec![answer(ask, b"no"), answer("200 OK", b"leaked")]);
    let response = get(port, "/private", 1024).unwrap();
    assert_eq!(response.status, 401);
    assert!(response.body.is_empty());
    requests.recv().unwrap();
    assert!(
        requests.recv_timeout(Duration::from_millis(300)).is_err(),
        "the request was sent again"
    );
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
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (done, wait) = mpsc::channel::<()>();
    let silent = thread::spawn(move || {
        let connection = listener.accept();
        // Hold the connection open, without a word, until the test ends.
        let _ = wait.recv();
        drop(connection);
    });
    let url = HttpsUrl::parse("https://example.com/", Purpose::Source).unwrap();
    let request = Request {
        url: &url,
        timeout_ms: 300,
        total_ms: 1_000,
        max_bytes: 1024,
    };
    let target = Target {
        host: "127.0.0.1",
        port,
        path: "/",
        secure: false,
        proxy: false,
    };
    assert_eq!(exchange(&target, &request), Err(FetchError::Timeout));
    drop(done);
    silent.join().unwrap();
}

#[test]
fn a_port_nobody_listens_on_is_unreachable() {
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    // Windows may spend the whole timeout retrying before it gives up.
    let outcome = get(port, "/", 1024);
    assert!(
        matches!(outcome, Err(FetchError::Unreachable | FetchError::Timeout)),
        "{outcome:?}"
    );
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
