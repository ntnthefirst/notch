use super::testing::{FakeFetcher, moved, ok, status};
use super::*;
use crate::widgets::source::Purpose;

const START: &str = "https://api.example.com/v1/data";

fn run(replies: Vec<Result<Response, FetchError>>) -> (Result<Value, SourceError>, Vec<String>) {
    let fetcher = FakeFetcher::new(replies);
    let url = HttpsUrl::parse(START, Purpose::Source).unwrap();
    let result = fetch(&fetcher, &url);
    (result, fetcher.asked())
}

#[test]
fn an_answer_is_read_as_json() {
    let (result, asked) = run(vec![ok(r#"{"stars": 42, "name": "notch"}"#)]);
    let value = result.unwrap();
    assert_eq!(value.lookup("stars").and_then(Value::as_i64), Some(42));
    assert_eq!(asked, [START]);
}

#[test]
fn any_json_value_is_an_answer() {
    for body in ["[1, 2, 3]", "\"text\"", "12.5", "null", "\u{feff}{}"] {
        assert!(run(vec![ok(body)]).0.is_ok(), "{body}");
    }
}

#[test]
fn every_kind_of_redirect_is_followed_to_https() {
    for code in REDIRECTS {
        let (result, asked) = run(vec![
            moved(code, "https://cdn.example.net/data.json"),
            ok("{}"),
        ]);
        assert!(result.is_ok(), "{code}");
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
        assert_eq!(result, Err(SourceError::Redirect), "{target}");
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
        assert_eq!(result, Err(SourceError::Redirect), "{target}");
        assert_eq!(asked, [START], "{target}");
    }
}

#[test]
fn a_redirect_without_an_address_is_refused() {
    let (result, asked) = run(vec![status(302)]);
    assert_eq!(result, Err(SourceError::Redirect));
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
    assert_eq!(result, Err(SourceError::TooManyRedirects));
    assert_eq!(asked.len(), REDIRECTS_MAX + 1);
}

#[test]
fn any_other_status_is_an_error() {
    for code in [
        100, 201, 204, 206, 300, 304, 305, 400, 401, 403, 404, 429, 500, 503,
    ] {
        let (result, asked) = run(vec![status(code)]);
        assert_eq!(result, Err(SourceError::Status(code)));
        assert_eq!(asked.len(), 1);
    }
}

#[test]
fn an_answer_that_is_not_json_is_an_error() {
    let deep = "[".repeat(RESPONSE_MAX_DEPTH + 1) + &"]".repeat(RESPONSE_MAX_DEPTH + 1);
    for body in [
        "",
        "<html><script>alert(1)</script></html>",
        "{\"a\": 1,}",
        "{'a': 1}",
        "{\"a\": 1} trailing",
        "NaN",
        deep.as_str(),
    ] {
        assert_eq!(run(vec![ok(body)]).0, Err(SourceError::NotJson), "{body}");
    }
    let not_utf8 = Ok(Response {
        status: 200,
        location: None,
        body: vec![b'"', 0xff, 0xfe, b'"'],
    });
    assert_eq!(run(vec![not_utf8]).0, Err(SourceError::NotJson));
}

#[test]
fn nesting_up_to_the_limit_is_read() {
    let deep = "[".repeat(RESPONSE_MAX_DEPTH) + &"]".repeat(RESPONSE_MAX_DEPTH);
    assert!(run(vec![ok(&deep)]).0.is_ok());
}

#[test]
fn an_answer_past_the_size_limit_is_refused_even_from_a_careless_fetcher() {
    let at_limit = format!("\"{}\"", "a".repeat(RESPONSE_MAX_BYTES - 2));
    assert!(run(vec![ok(&at_limit)]).0.is_ok());
    let over = format!("\"{}\"", "a".repeat(RESPONSE_MAX_BYTES - 1));
    assert_eq!(
        run(vec![ok(&over)]).0,
        Err(SourceError::Fetch(FetchError::TooLarge))
    );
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
        assert_eq!(result, Err(SourceError::Fetch(error)));
        assert_eq!(asked.len(), 1);
    }
    // Also in the middle of a chain.
    let (result, asked) = run(vec![
        moved(302, "https://cdn.example.net/x"),
        Err(FetchError::Timeout),
    ]);
    assert_eq!(result, Err(SourceError::Fetch(FetchError::Timeout)));
    assert_eq!(asked.len(), 2);
}

#[test]
fn every_error_has_its_own_sentence_in_both_languages() {
    let errors = [
        SourceError::Fetch(FetchError::Timeout),
        SourceError::Fetch(FetchError::TooLarge),
        SourceError::Fetch(FetchError::Unreachable),
        SourceError::Fetch(FetchError::Insecure),
        SourceError::Fetch(FetchError::Local),
        SourceError::Fetch(FetchError::Failed),
        SourceError::Status(404),
        SourceError::Redirect,
        SourceError::TooManyRedirects,
        SourceError::NotJson,
    ];
    for lang in Lang::ALL {
        let mut seen = Vec::new();
        for error in errors {
            let sentence = error.sentence(lang);
            assert!(!sentence.trim().is_empty(), "{error:?}");
            assert!(!seen.contains(&sentence), "{error:?}");
            seen.push(sentence);
        }
    }
    assert!(
        SourceError::Status(404)
            .sentence(Lang::Nl)
            .ends_with(" 404")
    );
}
