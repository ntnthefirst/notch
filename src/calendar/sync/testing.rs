//! A network for tests: it answers from a script and contacts nobody.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::{Fetch, FetchError, Request, Response};

/// What a request asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub link: String,
    pub etag: Option<String>,
    pub modified: Option<String>,
    pub max_bytes: usize,
    pub timeout: Duration,
}

#[derive(Default)]
struct Script {
    answers: VecDeque<Result<Response, FetchError>>,
    asked: Vec<Asked>,
}

/// Gives the scripted answers in order, and `Offline` once they run out.
#[derive(Clone, Default)]
pub struct FakeFetch(Arc<Mutex<Script>>);

impl FakeFetch {
    pub fn answer(&self, answer: Result<Response, FetchError>) {
        self.0.lock().unwrap().answers.push_back(answer);
    }

    /// Every request so far, in order.
    pub fn asked(&self) -> Vec<Asked> {
        self.0.lock().unwrap().asked.clone()
    }
}

impl Fetch for FakeFetch {
    fn fetch(&self, request: &Request<'_>) -> Result<Response, FetchError> {
        let mut script = self.0.lock().unwrap();
        script.asked.push(Asked {
            link: request.link.to_owned(),
            etag: request.etag.map(str::to_owned),
            modified: request.modified.map(str::to_owned),
            max_bytes: request.max_bytes,
            timeout: request.timeout,
        });
        script
            .answers
            .pop_front()
            .unwrap_or(Err(FetchError::Offline))
    }
}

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
    Response::Fresh {
        body: feed(title),
        etag: etag.map(str::to_owned),
        modified: modified.map(str::to_owned),
    }
}
