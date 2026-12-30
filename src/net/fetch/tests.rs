use super::*;
use crate::net::Purpose;
use crate::net::testing::{Asked, FakeFetcher, moved, ok, status};

const START: &str = "https://api.example.com/v1/data";
const STEP_MS: u32 = 1_500;
const TOTAL_MS: u64 = 4_000;
const MAX_BYTES: usize = 64;

fn run(replies: Vec<Result<Response, FetchError>>) -> (Result<Response, FollowError>, Vec<String>) {
    let fetcher = FakeFetcher::new(replies);
    let result = follow_from_start(&fetcher);
    (result, fetcher.asked())
}

fn follow_from_start(fetcher: &FakeFetcher) -> Result<Response, FollowError> {
    let url = HttpsUrl::parse(START, Purpose::Source).unwrap();
    let first = Request {
        url: &url,
        timeout_ms: STEP_MS,
        total_ms: TOTAL_MS,
        max_bytes: MAX_BYTES,
    };
    follow(fetcher, &first)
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
fn every_request_along_the_way_keeps_the_limits_of_the_first() {
    let fetcher = FakeFetcher::new(vec![
        moved(302, "https://cdn.example.net/x"),
        moved(307, "/y"),
        ok("{}"),
    ]);
    follow_from_start(&fetcher).unwrap();
    let asked = |url: &str| Asked {
        url: url.to_owned(),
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
