//! One connection: read a request head, find its route, answer, close.

use std::fs;
use std::io::Write;
use std::net::{Shutdown, TcpStream};

use super::super::http::{Head, Parsed, Reply, Status, parse_head};
use super::super::json::{self, Listed};
use super::super::page;
use super::super::routes::{self, Route};
use super::link::Link;
use super::{Shared, transfer};

const READ_BYTES: usize = 2048;
const PAGE_TYPE: &str = "text/html; charset=utf-8";
pub const JSON_TYPE: &str = "application/json";

/// Serves the one request a connection may make.
pub fn serve(mut link: Link) {
    if let Some(status) = answer(&mut link) {
        let _ = link.write_all(&Reply::empty(status).head());
    }
    link.finish();
}

/// Tells a connection there is no room for it. This runs on the listener
/// thread, so it does not wait for anything: a new connection always has
/// room for these few bytes. `stream` must be in non-blocking mode.
pub fn refuse(mut stream: TcpStream) {
    let _ = stream.write_all(&Reply::empty(Status::Unavailable).head());
    let _ = stream.shutdown(Shutdown::Write);
}

/// Handles the request. Returns the status that is still to be sent, or
/// `None` when the answer is out or the client is gone.
fn answer(link: &mut Link) -> Option<Status> {
    let (head, body) = match read_head(link) {
        Ok(request) => request,
        Err(status) => return status,
    };
    let route = match routes::route(&head, &link.shared.token) {
        Ok(route) => route,
        Err(status) => return Some(status),
    };
    // From here on the client has shown the token.
    link.shared
        .session(|session, now| session.admitted(link.id, now));
    match route {
        Route::Page => {
            link.shared.session(|session, now| session.visited(now));
            let lang = page::language(head.header("accept-language"), link.shared.language);
            let page = page::render(lang, link.shared.http.max_body_bytes);
            send(
                link,
                &Reply::with_body(PAGE_TYPE, page.len() as u64),
                page.as_bytes(),
            )
        }
        Route::List => {
            let list = file_list(&link.shared);
            send(
                link,
                &Reply::with_body(JSON_TYPE, list.len() as u64),
                list.as_bytes(),
            )
        }
        Route::Download(index) => transfer::send_file(link, index),
        Route::Upload { name } => {
            let length = head.content_length.unwrap_or(0);
            transfer::receive_file(link, &name, length, &body)
        }
    }
}

/// Reads until the head is complete. Also returns the bytes that arrived
/// after it, which are the start of the body.
fn read_head(link: &mut Link) -> Result<(Head, Vec<u8>), Option<Status>> {
    let mut received = Vec::new();
    let mut chunk = [0_u8; READ_BYTES];
    loop {
        // Closed, out of time, or broken: nobody to answer.
        let count = link.read(&mut chunk).ok_or(None)?;
        received.extend_from_slice(&chunk[..count]);
        match parse_head(&received, &link.shared.http) {
            Ok(Parsed::Partial) => {}
            Ok(Parsed::Complete { head, body_start }) => {
                return Ok((head, received.split_off(body_start)));
            }
            Err(status) => return Err(Some(status)),
        }
    }
}

/// Writes a whole answer. A failure means the client is gone, and there is
/// nobody left to tell.
pub fn send(link: &mut Link, reply: &Reply<'_>, body: &[u8]) -> Option<Status> {
    link.write_all(&reply.head())?;
    link.write_all(body)?;
    None
}

/// The offered files that can be read right now, with their sizes.
fn file_list(shared: &Shared) -> String {
    let offered = shared.offered();
    let listed: Vec<Listed<'_>> = offered
        .iter()
        .enumerate()
        .filter_map(|(id, file)| {
            let metadata = fs::metadata(&file.path).ok()?;
            metadata.is_file().then_some(Listed {
                id,
                name: &file.name,
                size: metadata.len(),
            })
        })
        .collect();
    json::file_list(&listed)
}
