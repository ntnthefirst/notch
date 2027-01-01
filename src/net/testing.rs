//! A fetcher for tests and for the test profile: it answers from a script
//! and contacts nobody.

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{FetchError, Fetcher, Request, Response};

const OK: u16 = 200;
/// The pieces in which a download is handed over.
const PIECE: usize = 64 * 1024;

/// What one request asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub url: String,
    pub accept: String,
    pub etag: Option<String>,
    pub modified: Option<String>,
    pub timeout_ms: u32,
    pub total_ms: u64,
    pub max_bytes: usize,
}

#[derive(Default)]
struct Script {
    replies: VecDeque<Result<Response, FetchError>>,
    asked: Vec<Asked>,
    /// A folder that stands in for the servers once the script is out of
    /// replies.
    folder: Option<PathBuf>,
}

impl Script {
    /// The next reply. From the folder it is the file that is called what
    /// comes last in the address.
    fn reply(&mut self, url: &str) -> Result<Response, FetchError> {
        if let Some(reply) = self.replies.pop_front() {
            return reply;
        }
        let name = url.rsplit('/').next().unwrap_or_default();
        let folder = self.folder.as_deref().ok_or(FetchError::Unreachable)?;
        let body = fs::read(folder.join(name)).map_err(|_| FetchError::Unreachable)?;
        Ok(Response {
            status: OK,
            body,
            ..Response::default()
        })
    }
}

/// Gives the scripted replies in order. A copy shares the script, so a
/// test can hand one to a worker and still see what was asked. Without a
/// reply left, it is as if the PC were offline.
#[derive(Clone, Default)]
pub struct FakeFetcher(Arc<Mutex<Script>>);

impl FakeFetcher {
    pub fn new(replies: Vec<Result<Response, FetchError>>) -> Self {
        let fetcher = Self::default();
        fetcher.script().replies = replies.into();
        fetcher
    }

    /// Answers from the files in `folder`, for a whole app in a process of
    /// its own, that no test can hand a script.
    pub fn serving(folder: &Path) -> Self {
        let fetcher = Self::default();
        fetcher.script().folder = Some(folder.to_path_buf());
        fetcher
    }

    fn script(&self) -> MutexGuard<'_, Script> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds a reply to the end of the script.
    pub fn answer(&self, reply: Result<Response, FetchError>) {
        self.script().replies.push_back(reply);
    }

    /// Every address that was asked, in order.
    pub fn asked(&self) -> Vec<String> {
        let requests = self.requests();
        requests.into_iter().map(|asked| asked.url).collect()
    }

    /// Every request so far, in order.
    pub fn requests(&self) -> Vec<Asked> {
        self.script().asked.clone()
    }
}

impl Fetcher for FakeFetcher {
    fn get(&self, request: &Request<'_>) -> Result<Response, FetchError> {
        let mut script = self.script();
        script.asked.push(Asked {
            url: request.url.as_str().to_owned(),
            accept: request.accept.to_owned(),
            etag: request.etag.map(str::to_owned),
            modified: request.modified.map(str::to_owned),
            timeout_ms: request.timeout_ms,
            total_ms: request.total_ms,
            max_bytes: request.max_bytes,
        });
        script.reply(request.url.as_str())
    }

    fn download(
        &self,
        request: &Request<'_>,
        take: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<Response, FetchError> {
        let mut response = self.get(request)?;
        let body = std::mem::take(&mut response.body);
        if response.status == OK {
            if body.len() > request.max_bytes {
                return Err(FetchError::TooLarge);
            }
            if !body.chunks(PIECE).all(take) {
                return Err(FetchError::Failed);
            }
        }
        Ok(response)
    }
}

pub fn ok(body: &str) -> Result<Response, FetchError> {
    Ok(Response {
        status: OK,
        body: body.as_bytes().to_vec(),
        ..Response::default()
    })
}

pub fn status(status: u16) -> Result<Response, FetchError> {
    Ok(Response {
        status,
        body: b"ignored".to_vec(),
        ..Response::default()
    })
}

pub fn moved(status: u16, to: &str) -> Result<Response, FetchError> {
    Ok(Response {
        status,
        location: Some(to.to_owned()),
        ..Response::default()
    })
}
