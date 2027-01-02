use super::*;
use crate::net::Purpose;
use crate::net::testing::{Asked, FakeFetcher, moved, ok, status};
use crate::theme::net::HEADER_VALUE_MAX_CHARS;

const START: &str = "https://api.example.com/v1/data";
const STEP_MS: u32 = 1_500;
const TOTAL_MS: u64 = 4_000;
const MAX_BYTES: usize = 64;
const ACCEPT: &str = "text/plain";
const ETAG: &str = "\"v1\"";
const MODIFIED: &str = "Wed, 04 Mar 2026 08:00:00 GMT";

fn run(replies: Vec<Result<Response, FetchError>>) -> (Result<Response, FollowError>, Vec<String>) {
    let fetcher = FakeFetcher::new(replies);
    let result = follow_from_start(&fetcher);
    (result, fetcher.asked())
}

fn follow_from_start(fetcher: &FakeFetcher) -> Result<Response, FollowError> {
    let url = HttpsUrl::parse(START, Purpose::Source).unwrap();
    follow(fetcher, &request(&url))
}

fn request(url: &HttpsUrl) -> Request<'_> {
    Request {
        url,
        accept: ACCEPT,
        etag: Some(ETAG),
        modified: Some(MODIFIED),
        timeout_ms: STEP_MS,
        total_ms: TOTAL_MS,
        max_bytes: MAX_BYTES,
    }
}

#[test]
fn an_answer_that_is_no_redirect_is_handed_back_as_it_came() {
    for code in [
        100, 200, 201, 204, 206, 300, 304, 305, 400, 401, 403, 404, 429, 500, 503,
    ] {
        let (result, asked) = run(vec![status(code)]);
        assert_eq!(result, status(code).map_err(FollowError::Fetch), "{code}");
        assert_eq!(asked, [START]);
    }
}

#[test]
fn every_kind_of_redirect_is_followed_to_https() {
    for code in REDIRECTS {
        let (result, asked) = run(vec![
            moved(code, "https://cdn.example.net/data.json"),
            ok("{}"),
        ]);
        assert_eq!(result.unwrap().body, b"{}", "{code}");
        assert_eq!(asked, [START, "https://cdn.example.net/data.json"]);
    }
}

#[test]
fn a_redirect_on_the_same_server_keeps_the_server() {
    let (result, asked) = run(vec![moved(302, "/v2/data?x=1"), ok("{}")]);
    assert!(result.is_ok());
    assert_eq!(asked, [START, "https://api.example.com/v2/data?x=1"]);
}

#[test]
fn a_redirect_away_from_https_is_refused_before_anything_is_sent() {
    for target in [
        "http://api.example.com/v1/data",
        "ftp://example.com/",
        "file:///C:/Windows/win.ini",
        "javascript:alert(1)",
        "data.json",
        "",
    ] {
        let (result, asked) = run(vec![moved(301, target)]);
        assert_eq!(result, Err(FollowError::Redirect), "{target}");
        assert_eq!(asked, [START], "{target}");
    }
}

#[test]
fn a_redirect_into_the_local_network_is_refused_before_anything_is_sent() {
    for target in [
        "https://localhost/admin",
        "https://127.0.0.1:8443/",
        "https://192.168.1.1/",
        "https://10.0.0.5/metrics",
        "https://169.254.169.254/latest/meta-data/",
        "https://[::1]/",
        "https://[fd00::1]/",
        "//router/",
        "https://printer.local/",
        "https://2130706433/",
        "https://user:secret@example.com/",
    ] {
        let (result, asked) = run(vec![moved(307, target)]);
        assert_eq!(result, Err(FollowError::Redirect), "{target}");
        assert_eq!(asked, [START], "{target}");
    }
}

#[test]
fn a_redirect_without_an_address_is_refused() {
    let (result, asked) = run(vec![status(302)]);
    assert_eq!(result, Err(FollowError::Redirect));
    assert_eq!(asked.len(), 1);
}

#[test]
fn a_chain_of_redirects_ends() {
    let hop = |n: usize| moved(302, &format!("https://hop{n}.example.com/"));
    let fits: Vec<_> = (0..REDIRECTS_MAX).map(hop).chain([ok("{}")]).collect();
    let (result, asked) = run(fits);
    assert!(result.is_ok());
    assert_eq!(asked.len(), REDIRECTS_MAX + 1);

    let endless: Vec<_> = (0..=REDIRECTS_MAX).map(hop).collect();
    let (result, asked) = run(endless);
    assert_eq!(result, Err(FollowError::TooManyRedirects));
    assert_eq!(asked.len(), REDIRECTS_MAX + 1);
}

#[test]
fn what_the_fetcher_reports_is_passed_on() {
    for error in [
        FetchError::Timeout,
        FetchError::TooLarge,
        FetchError::Unreachable,
        FetchError::Insecure,
        FetchError::Local,
        FetchError::Failed,
    ] {
        let (result, asked) = run(vec![Err(error)]);
        assert_eq!(result, Err(FollowError::Fetch(error)));
        assert_eq!(asked.len(), 1);
    }
    // Also in the middle of a chain.
    let (result, asked) = run(vec![
        moved(302, "https://cdn.example.net/x"),
        Err(FetchError::Timeout),
    ]);
    assert_eq!(result, Err(FollowError::Fetch(FetchError::Timeout)));
    assert_eq!(asked.len(), 2);
}

#[test]
fn every_request_along_the_way_asks_what_the_first_asked() {
    let fetcher = FakeFetcher::new(vec![
        moved(302, "https://cdn.example.net/x"),
        moved(307, "/y"),
        ok("{}"),
    ]);
    follow_from_start(&fetcher).unwrap();
    let asked = |url: &str| Asked {
        url: url.to_owned(),
        accept: ACCEPT.to_owned(),
        etag: Some(ETAG.to_owned()),
        modified: Some(MODIFIED.to_owned()),
        timeout_ms: STEP_MS,
        total_ms: TOTAL_MS,
        max_bytes: MAX_BYTES,
    };
    let expected = [
        asked(START),
        asked("https://cdn.example.net/x"),
        asked("https://cdn.example.net/y"),
    ];
    assert_eq!(fetcher.requests(), expected);
}

#[test]
fn a_request_names_what_it_wants_and_the_version_it_has() {
    let url = HttpsUrl::parse(START, Purpose::Source).unwrap();
    let both = request(&url);
    let expected =
        format!("Accept: {ACCEPT}\r\nIf-None-Match: {ETAG}\r\nIf-Modified-Since: {MODIFIED}\r\n");
    assert_eq!(both.headers(), expected);

    let first_time = Request {
        etag: None,
        modified: None,
        ..both
    };
    assert_eq!(first_time.headers(), format!("Accept: {ACCEPT}\r\n"));
}

#[test]
fn a_value_that_could_start_a_header_is_not_sent() {
    let url = HttpsUrl::parse(START, Purpose::Source).unwrap();
    let long = "v".repeat(HEADER_VALUE_MAX_CHARS + 1);
    for value in [
        "v1\r\nCookie: stolen",
        "v1\nX: y",
        "v\t1",
        "v\u{e9}",
        "v\u{0}",
        " v1",
        "v1 ",
        "",
        long.as_str(),
    ] {
        let request = Request {
            etag: Some(value),
            modified: Some(value),
            ..request(&url)
        };
        assert_eq!(
            request.headers(),
            format!("Accept: {ACCEPT}\r\n"),
            "{value:?}"
        );
        let request = Request {
            accept: value,
            ..request
        };
        assert_eq!(request.headers(), "", "{value:?}");
    }
    let fits = "v".repeat(HEADER_VALUE_MAX_CHARS);
    let request = Request {
        etag: Some(&fits),
        modified: Some("W/\"v 1\""),
        ..request(&url)
    };
    let expected =
        format!("Accept: {ACCEPT}\r\nIf-None-Match: {fits}\r\nIf-Modified-Since: W/\"v 1\"\r\n");
    assert_eq!(request.headers(), expected);
}

#[test]
fn addresses_versions_and_answers_stay_out_of_debug_output() {
    let url = HttpsUrl::parse(
        "https://calendar.example.com/private-key/basic.ics",
        Purpose::Source,
    )
    .unwrap();
    let request = Request {
        etag: Some("secret-version"),
        ..request(&url)
    };
    let response = Response {
        status: 302,
        location: Some("https://cdn.example.net/private-key".to_owned()),
        etag: Some("secret-version".to_owned()),
        modified: None,
        body: b"SUMMARY:Geheim overleg".to_vec(),
    };
    for shown in [
        format!("{url:?}"),
        format!("{request:?}"),
        format!("{response:?}"),
        format!("{:?}", Some(&url)),
    ] {
        for secret in ["example", "private", "secret", "Geheim", "basic"] {
            assert!(!shown.contains(secret), "{shown}");
        }
    }
    // What is shown is enough to tell requests and answers apart.
    assert!(format!("{request:?}").contains("conditional: true"));
    assert!(format!("{response:?}").contains("status: 302"));
    assert!(format!("{response:?}").contains("bytes: 22"));
}

#[test]
fn only_addresses_that_are_agreed_with_are_asked() {
    let known = |url: &HttpsUrl| url.host().ends_with("example.com");
    let run = |first: &str, replies| {
        let fetcher = FakeFetcher::new(replies);
        let url = HttpsUrl::parse(first, Purpose::Source).unwrap();
        let result = follow_among(&request(&url), &known, &mut |request| fetcher.get(request));
        (result, fetcher.asked().len())
    };
    let first = "https://a.example.com/";
    let on = moved(302, "https://b.example.com/x");
    let (answer, asked) = run(first, vec![on, ok("there")]);
    assert_eq!((answer.unwrap().body, asked), (b"there".to_vec(), 2));
    let away = moved(302, "https://example.org/x");
    assert_eq!(
        run(first, vec![away, ok("never")]),
        (Err(FollowError::Redirect), 1)
    );
    assert_eq!(
        run("https://example.org/", vec![ok("never")]),
        (Err(FollowError::Redirect), 0)
    );
}
