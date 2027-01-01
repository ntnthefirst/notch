//! Tests for the request head parser, mostly with input no browser sends.

use super::{Head, Limits, Method, Parsed, Status, parse_head};

const LIMITS: Limits = Limits {
    max_head_bytes: 1024,
    max_line_bytes: 256,
    max_headers: 8,
    max_body_bytes: 1000,
};

fn parse(request: &str) -> Result<Parsed, Status> {
    parse_head(request.as_bytes(), &LIMITS)
}

fn head(request: &str) -> Head {
    match parse(request) {
        Ok(Parsed::Complete { head, .. }) => head,
        other => panic!("not a complete head: {other:?}"),
    }
}

fn refusal(request: &str) -> Status {
    match parse(request) {
        Err(status) => status,
        other => panic!("not refused: {other:?}"),
    }
}

/// A request with the given first line and extra header lines.
fn request(line: &str, headers: &[&str]) -> String {
    let mut text = format!("{line}\r\nHost: 192.168.1.2:5000\r\n");
    for header in headers {
        text.push_str(header);
        text.push_str("\r\n");
    }
    text + "\r\n"
}

#[test]
fn a_plain_get_is_parsed() {
    let text = request("GET /abc/files?x=1 HTTP/1.1", &["Accept: */*"]);
    let parsed = parse(&text).unwrap();
    let Parsed::Complete { head, body_start } = parsed else {
        panic!("incomplete");
    };
    assert_eq!(head.method, Method::Get);
    assert_eq!(head.target, "/abc/files?x=1");
    assert_eq!(head.content_length, None);
    assert_eq!(body_start, text.len());
}

#[test]
fn header_names_ignore_case_and_values_lose_their_padding() {
    let head = head(&request(
        "GET / HTTP/1.1",
        &["ACCEPT-language: \t nl-BE, nl;q=0.9 \t", "X-Empty:"],
    ));
    assert_eq!(head.header("accept-language"), Some("nl-BE, nl;q=0.9"));
    assert_eq!(head.header("x-empty"), Some(""));
    assert_eq!(head.header("host"), Some("192.168.1.2:5000"));
    assert_eq!(head.header("missing"), None);
}

#[test]
fn a_head_that_arrives_in_pieces_is_partial_until_its_last_byte() {
    let text = request(
        "POST /abc/upload?name=a.txt HTTP/1.1",
        &["Content-Length: 5"],
    );
    let whole = parse(&text).unwrap();
    assert!(matches!(whole, Parsed::Complete { .. }));
    // A slow client: one byte at a time gives the same answer in the end.
    for len in 0..text.len() {
        assert_eq!(
            parse(&text[..len]),
            Ok(Parsed::Partial),
            "after {len} bytes"
        );
    }
}

#[test]
fn body_bytes_after_the_head_are_left_alone() {
    let text = request("POST /abc/upload HTTP/1.1", &["Content-Length: 6"]);
    let mut bytes = text.clone().into_bytes();
    // Binary, and it even looks like the end of a head.
    bytes.extend_from_slice(&[0x00, 0xFF, b'\r', b'\n', b'\r', b'\n']);
    let parsed = parse_head(&bytes, &LIMITS).unwrap();
    let Parsed::Complete { head, body_start } = parsed else {
        panic!("incomplete");
    };
    assert_eq!(head.content_length, Some(6));
    assert_eq!(body_start, text.len());
}

#[test]
fn a_post_states_its_length_within_the_limit() {
    let post = |headers: &[&str]| parse(&request("POST /abc/upload HTTP/1.1", headers));
    assert_eq!(post(&[]), Err(Status::LengthRequired));
    assert!(post(&["Content-Length: 0"]).is_ok());
    assert!(post(&["Content-Length: 1000"]).is_ok());
    assert_eq!(
        post(&["Content-Length: 1001"]),
        Err(Status::PayloadTooLarge)
    );
    assert_eq!(
        post(&["Content-Length: 9999999999999999999"]),
        Err(Status::PayloadTooLarge)
    );
}

#[test]
fn lengths_that_are_not_plain_numbers_are_refused() {
    for value in ["", "+5", "-1", "5 5", "5,5", "0x10", "5.0", "1e3", "five"] {
        let header = format!("Content-Length: {value}");
        let text = request("POST /abc/upload HTTP/1.1", &[&header]);
        assert_eq!(refusal(&text), Status::BadRequest, "{value:?}");
    }
    // Too many digits to be a length, and too many for 64 bits.
    let header = format!("Content-Length: {}", "9".repeat(20));
    let text = request("POST /abc/upload HTTP/1.1", &[&header]);
    assert_eq!(refusal(&text), Status::BadRequest);
}

#[test]
fn two_lengths_must_agree() {
    let same = request(
        "POST /a/upload HTTP/1.1",
        &["Content-Length: 7", "content-length: 7"],
    );
    assert_eq!(head(&same).content_length, Some(7));
    let different = request(
        "POST /a/upload HTTP/1.1",
        &["Content-Length: 7", "Content-Length: 8"],
    );
    assert_eq!(refusal(&different), Status::BadRequest);
}

#[test]
fn other_ways_to_send_a_body_are_refused() {
    let chunked = request("POST /a/upload HTTP/1.1", &["Transfer-Encoding: chunked"]);
    assert_eq!(refusal(&chunked), Status::NotImplemented);
    let both = request(
        "POST /a/upload HTTP/1.1",
        &["Content-Length: 3", "Transfer-Encoding: chunked"],
    );
    assert_eq!(refusal(&both), Status::NotImplemented);
    let expect = request(
        "POST /a/upload HTTP/1.1",
        &["Content-Length: 3", "Expect: 100-continue"],
    );
    assert_eq!(refusal(&expect), Status::ExpectationFailed);
    let get_with_body = request("GET /a/ HTTP/1.1", &["Content-Length: 3"]);
    assert_eq!(refusal(&get_with_body), Status::BadRequest);
}

#[test]
fn only_get_post_and_delete_are_read() {
    let delete = request("DELETE /mcp HTTP/1.1", &[]);
    let Ok(Parsed::Complete { head, .. }) = parse(&delete) else {
        panic!("a delete is a request like any other");
    };
    assert_eq!(head.method, Method::Delete);
    let with_body = request("DELETE /mcp HTTP/1.1", &["Content-Length: 3"]);
    assert_eq!(refusal(&with_body), Status::BadRequest);

    for method in ["HEAD", "PUT", "OPTIONS", "PATCH", "TRACE", "CONNECT"] {
        let text = request(&format!("{method} / HTTP/1.1"), &[]);
        assert_eq!(refusal(&text), Status::MethodNotAllowed, "{method}");
    }
    for method in ["get", "Post", "FETCH", "G\tET", ""] {
        let text = request(&format!("{method} / HTTP/1.1"), &[]);
        assert_eq!(refusal(&text), Status::BadRequest, "{method:?}");
    }
}

#[test]
fn only_http_1_1_is_spoken() {
    for version in ["HTTP/1.0", "HTTP/2.0", "HTTP/0.9", "HTTP/1.10"] {
        let text = request(&format!("GET / {version}"), &[]);
        assert_eq!(refusal(&text), Status::VersionNotSupported, "{version}");
    }
    for line in [
        "GET / http/1.1",
        "GET / HTCPCP/1.0",
        "GET /",
        "GET",
        "GET / HTTP/1.1 x",
    ] {
        assert_eq!(refusal(&request(line, &[])), Status::BadRequest, "{line:?}");
    }
}

#[test]
fn the_target_is_a_plain_path() {
    for target in ["*", "http://evil.example/", "abc", "//", "/a b", ""] {
        let text = request(&format!("GET {target} HTTP/1.1"), &[]);
        let expected = if target == "//" {
            None
        } else {
            Some(Status::BadRequest)
        };
        assert_eq!(parse(&text).err(), expected, "{target:?}");
    }
    assert_eq!(
        refusal(&request("GET /a\tb HTTP/1.1", &[])),
        Status::BadRequest
    );
    assert_eq!(
        refusal(&request("GET  / HTTP/1.1", &[])),
        Status::BadRequest
    );
}

#[test]
fn exactly_one_host_is_required() {
    assert_eq!(refusal("GET / HTTP/1.1\r\n\r\n"), Status::BadRequest);
    let twice = request("GET / HTTP/1.1", &["Host: other"]);
    assert_eq!(refusal(&twice), Status::BadRequest);
}

#[test]
fn malformed_header_lines_are_refused() {
    for header in [
        "NoColon",
        ": no name",
        "Bad Name: x",
        "Name : x",
        " folded: continuation",
        "\tfolded",
        "Na(me: x",
    ] {
        let text = request("GET / HTTP/1.1", &[header]);
        assert_eq!(refusal(&text), Status::BadRequest, "{header:?}");
    }
}

#[test]
fn stray_line_breaks_are_refused_at_once() {
    // Bare line feeds never make a head, so waiting for more is pointless.
    assert_eq!(refusal("GET / HTTP/1.1\nHost: x\n\n"), Status::BadRequest);
    assert_eq!(
        refusal("GET / HTTP/1.1\r\nHost: x\rX: y\r\n\r\n"),
        Status::BadRequest
    );
    assert_eq!(
        refusal("GET / HTTP/1.1\r\nHost: x\nEvil: y\r\n\r\n"),
        Status::BadRequest
    );
    assert_eq!(refusal("GET / HTTP/1.1\rHost"), Status::BadRequest);
    // A carriage return at the very end may still get its line feed.
    assert_eq!(parse("GET / HTTP/1.1\r"), Ok(Parsed::Partial));
    assert_eq!(
        parse("GET / HTTP/1.1\r\nHost: x\r\n\r"),
        Ok(Parsed::Partial)
    );
}

#[test]
fn bytes_no_browser_sends_are_refused_at_once() {
    // The start of a TLS handshake, for a client that tried https.
    let tls = [
        0x16, 0x03, 0x01, 0x02, 0x00, 0x01, 0x00, 0x01, 0xFC, 0x03, 0x03,
    ];
    assert_eq!(parse_head(&tls, &LIMITS), Err(Status::BadRequest));
    assert_eq!(
        parse_head(b"GET /\0 HTTP/1.1\r\n", &LIMITS),
        Err(Status::BadRequest)
    );
    assert_eq!(
        parse_head("GET /é HTTP/1.1\r\n".as_bytes(), &LIMITS),
        Err(Status::BadRequest)
    );
    assert_eq!(parse_head(&[0xFF; 64], &LIMITS), Err(Status::BadRequest));
    assert_eq!(parse_head(b"", &LIMITS), Ok(Parsed::Partial));
}

#[test]
fn a_long_request_line_is_refused_before_it_ends() {
    let line = format!("GET /{} HTTP/1.1", "a".repeat(300));
    assert_eq!(refusal(&request(&line, &[])), Status::UriTooLong);
    // No need to wait for the end of a line that is already too long.
    assert_eq!(refusal(&line[..260]), Status::UriTooLong);
    let fits = format!("GET /{} HTTP/1.1", "a".repeat(256 - 15));
    assert!(parse(&request(&fits, &[])).is_ok());
}

#[test]
fn huge_headers_are_refused() {
    let long = format!("X-Long: {}", "v".repeat(300));
    assert_eq!(
        refusal(&request("GET / HTTP/1.1", &[&long])),
        Status::HeadTooLarge
    );

    let many: Vec<String> = (0..8).map(|index| format!("X-{index}: v")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(
        refusal(&request("GET / HTTP/1.1", &many)),
        Status::HeadTooLarge
    );
    assert!(parse(&request("GET / HTTP/1.1", &many[..7])).is_ok());
}

#[test]
fn a_head_that_never_ends_is_refused_at_the_limit() {
    // Many short, valid lines: only the total gives it away.
    let mut text = String::from("GET / HTTP/1.1\r\nHost: x\r\n");
    while text.len() < 2000 {
        text.push_str("X-Filler: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n");
    }
    assert_eq!(parse(&text[..1000]), Ok(Parsed::Partial));
    assert_eq!(refusal(&text[..1021]), Status::HeadTooLarge);
    assert_eq!(refusal(&text), Status::HeadTooLarge);
    // A megabyte of nothing but filler costs one look.
    let endless = "A".repeat(1 << 20);
    assert!(parse(&endless).is_err());
}

#[test]
fn a_head_exactly_at_the_limit_is_accepted() {
    let mut text = String::from("GET / HTTP/1.1\r\nHost: x\r\n");
    for _ in 0..3 {
        text.push_str(&format!("X-F: {}\r\n", "f".repeat(243)));
    }
    let padding = 1024 - text.len() - "X-P: \r\n\r\n".len();
    text.push_str(&format!("X-P: {}\r\n\r\n", "p".repeat(padding)));
    assert_eq!(text.len(), 1024);
    assert!(matches!(parse(&text), Ok(Parsed::Complete { .. })));
    // One byte more is one too many.
    let over = text.replacen("X-P: ", "X-P: p", 1);
    assert_eq!(refusal(&over), Status::HeadTooLarge);
}
