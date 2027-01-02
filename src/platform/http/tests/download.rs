//! An answer that is handed over while it comes in.

use super::*;

/// The pieces that came and what was answered in the end.
fn download(
    port: u16,
    max_bytes: usize,
    take: &mut dyn FnMut(&[u8]) -> bool,
) -> Result<Response, FetchError> {
    let target = Target {
        host: "127.0.0.1",
        port,
        path: "/notch.exe",
        secure: false,
        way: Way::Direct,
        peers: Peers::Loopback,
    };
    let url = HttpsUrl::parse("https://example.com/", Purpose::Source).unwrap();
    let request = Request {
        url: &url,
        accept: "application/octet-stream",
        etag: None,
        modified: None,
        timeout_ms: PATIENT_STEP_MS,
        total_ms: PATIENT_TOTAL_MS,
        max_bytes,
    };
    pass_on(&target, &request, take)
}

#[test]
fn a_large_answer_comes_in_pieces_and_is_not_kept() {
    let file = crate::testing::noise(300_000, 7);
    let (port, _requests) = serve(vec![answer("200 OK", &file)]);
    let (mut got, mut pieces) = (Vec::new(), 0);
    let response = download(port, file.len(), &mut |piece| {
        got.extend_from_slice(piece);
        pieces += 1;
        true
    });
    let response = response.unwrap();
    assert_eq!(response.status, 200);
    assert!(response.body.is_empty());
    assert!(got == file);
    assert!(pieces > 1);
}

#[test]
fn nothing_past_the_limit_is_handed_over() {
    let (port, _requests) = serve(vec![answer("200 OK", &[1; 5_000])]);
    let mut got = 0;
    let result = download(port, 4_999, &mut |piece| {
        got += piece.len();
        true
    });
    assert_eq!(result, Err(FetchError::TooLarge));
    assert!(got <= 4_999);
}

#[test]
fn whoever_takes_the_answer_can_end_it() {
    let (port, _requests) = serve(vec![answer("200 OK", &[1; 100_000])]);
    let mut pieces = 0;
    let result = download(port, 100_000, &mut |_| {
        pieces += 1;
        false
    });
    assert_eq!((result, pieces), (Err(FetchError::Failed), 1));
}

#[test]
fn a_redirect_hands_nothing_over() {
    let moved = b"HTTP/1.1 302 Found\r\nLocation: https://example.org/a\r\n\
                  Content-Length: 4\r\nConnection: close\r\n\r\nbody";
    let (port, _requests) = serve(vec![moved.to_vec()]);
    let response = download(port, 100, &mut |_| panic!("a piece of a redirect"));
    let response = response.unwrap();
    assert_eq!(response.status, 302);
    assert_eq!(response.location.as_deref(), Some("https://example.org/a"));
}
