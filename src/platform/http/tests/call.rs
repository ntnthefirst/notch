//! Requests with a method, headers and a body of their own.

use super::*;

/// A server that takes one request with its body, and answers it.
fn take(reply: Vec<u8>) -> (u16, Receiver<(String, Vec<u8>)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (seen, requests) = mpsc::channel();
    thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let head = read_request(&mut stream);
        let length = head.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            let found = name.eq_ignore_ascii_case("content-length");
            found.then(|| value.trim().parse::<usize>().ok())?
        });
        let mut body = vec![0; length.unwrap_or(0)];
        let _ = stream.read_exact(&mut body);
        let _ = stream.write_all(&reply);
        let _ = seen.send((head, body));
    });
    (port, requests)
}

fn send(
    port: u16,
    method: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Result<Response, FetchError> {
    let target = Target {
        host: "127.0.0.1",
        port,
        path: "/agenda/1.ics",
        secure: false,
        way: Way::Direct,
        peers: Peers::Loopback,
    };
    let url = HttpsUrl::parse("https://example.com/", Purpose::Source).unwrap();
    let call = Call {
        method,
        url: &url,
        headers,
        body,
        timeout_ms: PATIENT_STEP_MS,
        total_ms: PATIENT_TOTAL_MS,
        max_bytes: 1024,
    };
    place(&target, &call)
}

#[test]
fn a_call_sends_its_method_its_headers_and_its_body() {
    let reply =
        b"HTTP/1.1 201 Created\r\nETag: \"7\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    let (port, requests) = take(reply.to_vec());
    let headers = [("Authorization", "Basic YTpi"), ("If-None-Match", "*")];
    let body = b"BEGIN:VCALENDAR\r\n\x00\xff";
    let response = send(port, "PUT", &headers, body).unwrap();
    assert_eq!(
        (response.status, response.etag.as_deref()),
        (201, Some("\"7\""))
    );
    let (head, sent) = requests.recv().unwrap();
    assert!(head.starts_with("PUT /agenda/1.ics HTTP/1.1\r\n"), "{head}");
    assert!(head.contains("Authorization: Basic YTpi\r\n"));
    assert!(head.contains("If-None-Match: *\r\n"));
    assert_eq!(sent, body);
}

#[test]
fn an_answer_in_many_parts_is_read_within_the_limit() {
    let (port, _requests) = take(answer("207 Multi-Status", b"<a/>"));
    let response = send(port, "PROPFIND", &[("Depth", "1")], b"<b/>").unwrap();
    assert_eq!(
        (response.status, response.body.as_slice()),
        (207, &b"<a/>"[..])
    );
    let (port, _requests) = take(answer("207 Multi-Status", &[b'a'; 2048]));
    assert_eq!(send(port, "REPORT", &[], b"x"), Err(FetchError::TooLarge));
}

#[test]
fn a_redirect_or_a_refusal_comes_back_as_it_is() {
    let moved = b"HTTP/1.1 302 Found\r\nLocation: https://elders.example/\r\n\
        Content-Length: 0\r\nConnection: close\r\n\r\n";
    let (port, _requests) = take(moved.to_vec());
    let response = send(port, "REPORT", &[], b"x").unwrap();
    assert_eq!(
        response.location.as_deref(),
        Some("https://elders.example/")
    );
    let refused = b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"x\"\r\n\
        Content-Length: 0\r\nConnection: close\r\n\r\n";
    let (port, _requests) = take(refused.to_vec());
    assert_eq!(send(port, "DELETE", &[], b"").unwrap().status, 401);
}

#[test]
fn a_header_that_is_not_one_plain_line_sends_nothing() {
    for value in ["", "a\r\nX: y", "\u{e9}", &"a".repeat(4096)] {
        // Nobody listens on port 9: it would fail in another way.
        let sent = send(9, "PUT", &[("If-Match", value)], b"x");
        assert_eq!(sent, Err(FetchError::Failed), "{value:?}");
    }
}
