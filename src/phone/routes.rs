//! Which request means what. Every path starts with the token; anything
//! else is "not found", without a hint about what would have been found.

use super::http::{Head, Method, Status, percent_decode};
use super::token::Token;

/// Header that may carry an upload's file name, percent-encoded, when it is
/// not in the query.
pub const NAME_HEADER: &str = "x-file-name";
/// More digits than any real list of offered files needs.
const MAX_INDEX_DIGITS: usize = 6;

/// What a request asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    /// The page itself.
    Page,
    /// The list of offered files, as JSON.
    List,
    /// One offered file, by its position in the list. Never by a path.
    Download(usize),
    /// A file sent by the phone, with the name the phone gave it. The name
    /// is untrusted and has to be sanitised before use.
    Upload { name: String },
}

/// Finds the route for a parsed request, or the status to refuse it with.
pub fn route(head: &Head, token: &Token) -> Result<Route, Status> {
    let (path, query) = head.target.split_once('?').unwrap_or((&head.target, ""));
    let (candidate, rest) = path
        .strip_prefix('/')
        .and_then(|after| after.split_once('/'))
        .ok_or(Status::NotFound)?;
    if !token.matches(candidate) {
        return Err(Status::NotFound);
    }

    // The path is compared as sent, never decoded or normalised, so there
    // is no second spelling of a route to slip through.
    let method = if rest == "upload" {
        Method::Post
    } else {
        Method::Get
    };
    let found = match rest {
        "" => Route::Page,
        "files" => Route::List,
        "upload" => Route::Upload {
            name: String::new(),
        },
        other => Route::Download(download_index(other).ok_or(Status::NotFound)?),
    };
    if head.method != method {
        return Err(Status::MethodNotAllowed);
    }
    match found {
        Route::Upload { .. } => Ok(Route::Upload {
            name: upload_name(query, head)?,
        }),
        other => Ok(other),
    }
}

/// The index in `file/<index>`: plain digits, written one way only.
fn download_index(rest: &str) -> Option<usize> {
    let digits = rest.strip_prefix("file/")?;
    let plain = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    let canonical = digits == "0" || !digits.starts_with('0');
    if !plain || !canonical || digits.len() > MAX_INDEX_DIGITS {
        return None;
    }
    digits.parse().ok()
}

/// The file name of an upload: from the query when it is there, otherwise
/// from the header. No name at all is fine; the file then gets a default.
fn upload_name(query: &str, head: &Head) -> Result<String, Status> {
    let in_query = query.split('&').find_map(|pair| pair.strip_prefix("name="));
    let encoded = in_query
        .or_else(|| head.header(NAME_HEADER))
        .unwrap_or_default();
    percent_decode(encoded).ok_or(Status::BadRequest)
}

#[cfg(test)]
mod tests {
    use super::super::http::{Limits, Parsed, parse_head};
    use super::super::names;
    use super::*;

    fn token() -> Token {
        Token::from_random(*b"sixteen random b")
    }

    fn head(method: &str, target: &str, headers: &str) -> Head {
        let text = format!("{method} {target} HTTP/1.1\r\nHost: h\r\n{headers}\r\n");
        match parse_head(text.as_bytes(), &Limits::default()) {
            Ok(Parsed::Complete { head, .. }) => head,
            other => panic!("{target:?} did not parse: {other:?}"),
        }
    }

    fn get(path: &str) -> Result<Route, Status> {
        let target = format!("/{}{path}", token().as_str());
        route(&head("GET", &target, ""), &token())
    }

    fn post(path: &str, headers: &str) -> Result<Route, Status> {
        let target = format!("/{}{path}", token().as_str());
        let headers = format!("Content-Length: 1\r\n{headers}");
        route(&head("POST", &target, &headers), &token())
    }

    #[test]
    fn the_four_routes_are_found() {
        assert_eq!(get("/"), Ok(Route::Page));
        assert_eq!(get("/files"), Ok(Route::List));
        assert_eq!(get("/file/0"), Ok(Route::Download(0)));
        assert_eq!(get("/file/41"), Ok(Route::Download(41)));
        let upload = Route::Upload {
            name: "a b.txt".to_owned(),
        };
        assert_eq!(post("/upload?name=a%20b.txt", ""), Ok(upload));
    }

    #[test]
    fn a_query_added_by_an_app_does_not_break_the_page() {
        assert_eq!(get("/?fbclid=abc&utm_source=qr"), Ok(Route::Page));
        assert_eq!(get("/files?t=123"), Ok(Route::List));
    }

    #[test]
    fn wrong_tokens_get_not_found_whatever_else_they_ask() {
        let real = token();
        let text = real.as_str();
        let other = Token::from_random([9; 16]);
        let shorter = &text[..20];
        let targets = [
            "/".to_owned(),
            "//".to_owned(),
            "/files".to_owned(),
            "/upload".to_owned(),
            format!("/{text}"),
            format!("/{shorter}/"),
            format!("/{text}x/"),
            format!("/{}/", text.to_lowercase()),
            format!("/{}/", other.as_str()),
            format!("//{text}/"),
            format!("/x/{text}/"),
            format!("/%2F{text}/"),
            format!("/{}/files", "A".repeat(3000)),
            format!("/?token={text}"),
        ];
        for target in targets {
            for method in ["GET", "POST"] {
                let headers = if method == "POST" {
                    "Content-Length: 0\r\n"
                } else {
                    ""
                };
                let result = route(&head(method, &target, headers), &real);
                assert_eq!(result, Err(Status::NotFound), "{method} {target}");
            }
        }
    }

    #[test]
    fn nothing_but_the_exact_routes_exists_behind_the_token() {
        for path in [
            "",
            "/FILES",
            "/files/",
            "/files/..",
            "/file",
            "/file/",
            "/page",
            "/index.html",
            "/upload/",
            "/upload/x",
            "/./",
            "/../",
            "//",
        ] {
            assert_eq!(get(path), Err(Status::NotFound), "{path:?}");
        }
    }

    #[test]
    fn a_download_names_an_index_and_nothing_else() {
        for path in [
            "/file/-1",
            "/file/+1",
            "/file/01",
            "/file/00",
            "/file/1/",
            "/file/1/..",
            "/file/1.0",
            "/file/0x1",
            "/file/%30",
            "/file/1%00",
            "/file/1234567",
            "/file/99999999999999999999999999",
            "/file/../../Windows/win.ini",
            "/file/..%2F..%2Fsecret.txt",
            "/file/C:%5CUsers%5Cx",
            "/file/photo.jpg",
        ] {
            assert_eq!(get(path), Err(Status::NotFound), "{path:?}");
        }
        assert_eq!(get("/file/999999"), Ok(Route::Download(999_999)));
    }

    #[test]
    fn each_route_has_one_method() {
        assert_eq!(get("/upload?name=a"), Err(Status::MethodNotAllowed));
        for path in ["/", "/files", "/file/0"] {
            assert_eq!(post(path, ""), Err(Status::MethodNotAllowed), "{path:?}");
        }
        // Still nothing to learn without the token.
        assert_eq!(post("/nope", ""), Err(Status::NotFound));
    }

    #[test]
    fn the_upload_name_comes_from_the_query_or_the_header() {
        let named = |name: &str| {
            Ok(Route::Upload {
                name: name.to_owned(),
            })
        };
        assert_eq!(post("/upload?name=%E6%97%A5.jpg", ""), named("日.jpg"));
        assert_eq!(
            post("/upload?x=1&name=b.txt&name=c.txt", ""),
            named("b.txt")
        );
        assert_eq!(
            post("/upload", "X-File-Name: d%20e.txt\r\n"),
            named("d e.txt")
        );
        assert_eq!(
            post("/upload?name=q.txt", "X-File-Name: h.txt\r\n"),
            named("q.txt")
        );
        assert_eq!(post("/upload", ""), named(""));
        assert_eq!(post("/upload?name=", ""), named(""));
    }

    #[test]
    fn a_badly_encoded_upload_name_is_refused() {
        for query in ["name=%", "name=%zz", "name=%ff", "name=a%2"] {
            let path = format!("/upload?{query}");
            assert_eq!(post(&path, ""), Err(Status::BadRequest), "{query}");
        }
        assert_eq!(
            post("/upload", "X-File-Name: %c0%af\r\n"),
            Err(Status::BadRequest)
        );
    }

    #[test]
    fn a_hostile_upload_name_is_harmless_once_sanitised() {
        for (query, saved_as) in [
            ("name=..%2F..%2F..%2FWindows%2Fevil.dll", "evil.dll"),
            ("name=..%5C..%5Cstartup.bat", "startup.bat"),
            ("name=C%3A%5Cboot.ini", "boot.ini"),
            ("name=%2e%2e", "file"),
            ("name=%00", "file"),
            ("name=NUL", "_NUL"),
            ("name=a.txt%3Astream", "a.txt_stream"),
        ] {
            let Ok(Route::Upload { name }) = post(&format!("/upload?{query}"), "") else {
                panic!("{query} was not an upload");
            };
            assert_eq!(names::sanitize(&name, "file"), saved_as, "{query}");
        }
    }
}
