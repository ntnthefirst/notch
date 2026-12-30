//! A fetcher for tests: it answers from a script and contacts nobody.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use super::{FetchError, Fetcher, Request, Response};

const OK: u16 = 200;

/// What one request asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub url: String,
    pub timeout_ms: u32,
    pub total_ms: u64,
    pub max_bytes: usize,
}

#[derive(Default)]
struct Script {
    replies: VecDeque<Result<Response, FetchError>>,
    asked: Vec<Asked>,
}

/// Gives the scripted replies in order. A copy shares the script, so a
/// test can hand one to a worker and still see what was asked.
#[derive(Clone, Default)]
pub struct FakeFetcher(Arc<Mutex<Script>>);

impl FakeFetcher {
    pub fn new(replies: Vec<Result<Response, FetchError>>) -> Self {
        let fetcher = Self::default();
        fetcher.0.lock().unwrap().replies = replies.into();
        fetcher
    }

    /// Every address that was asked, in order.
    pub fn asked(&self) -> Vec<String> {
        let requests = self.requests();
        requests.into_iter().map(|asked| asked.url).collect()
    }

    /// Every request so far, in order.
    pub fn requests(&self) -> Vec<Asked> {
        self.0.lock().unwrap().asked.clone()
    }
}

impl Fetcher for FakeFetcher {
    fn get(&self, request: &Request<'_>) -> Result<Response, FetchError> {
        let mut script = self.0.lock().unwrap();
        script.asked.push(Asked {
            url: request.url.as_str().to_owned(),
            timeout_ms: request.timeout_ms,
            total_ms: request.total_ms,
            max_bytes: request.max_bytes,
        });
        let reply = script.replies.pop_front();
        reply.expect("the test asked more often than it scripted")
    }
}

pub fn ok(body: &str) -> Result<Response, FetchError> {
    Ok(Response {
        status: OK,
        location: None,
        body: body.as_bytes().to_vec(),
    })
}

pub fn status(status: u16) -> Result<Response, FetchError> {
    Ok(Response {
        status,
        location: None,
        body: b"ignored".to_vec(),
    })
}

pub fn moved(status: u16, to: &str) -> Result<Response, FetchError> {
    Ok(Response {
        status,
        location: Some(to.to_owned()),
        body: Vec::new(),
    })
}
