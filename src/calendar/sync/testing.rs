//! What a server of calendars sends, for tests. The network itself is the
//! scripted fetcher of [`crate::net::testing`], which contacts nobody.

use crate::net::Response;

/// A feed with one event that has the given title.
pub fn feed(title: &str) -> Vec<u8> {
    format!(
        "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:{title}\r\nDTSTART:20260305T090000Z\r\n\
         SUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
    .into_bytes()
}

/// A server that sends a feed and calls its version by these names.
pub fn fresh(title: &str, etag: Option<&str>, modified: Option<&str>) -> Response {
    Response {
        status: 200,
        etag: etag.map(str::to_owned),
        modified: modified.map(str::to_owned),
        body: feed(title),
        ..Response::default()
    }
}

/// A server that says the feed is still the version the request named.
pub fn not_modified() -> Response {
    answer(304)
}

/// A server that answers with this status and nothing else.
pub fn answer(status: u16) -> Response {
    Response {
        status,
        ..Response::default()
    }
}
