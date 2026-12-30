//! The helper's side: hand the files to the running panel.
//!
//! One message to the panel holds only so much. A long list of files goes
//! over in several messages, one after the other; the panel puts them back
//! together, as it does with the files of many helpers.

use std::time::{Duration, Instant};

use super::Failure;
use super::check::Unfit;
use crate::ipc::{IpcError, Request, Response, client};
use crate::json::{self, Value};
use crate::shelf::targets::Target;
use crate::theme::ai::FRAME_MAX_BYTES;
use crate::theme::handover::{ANSWER_MS, CONNECT_MS};

/// Hands `files`, whole paths, to the panel that listens at `endpoint`.
///
/// When this fails half way through a long list, the panel keeps the files
/// it already took: the helper cannot take them back, and says that not
/// all went well.
pub fn deliver(endpoint: &str, action: Target, files: &[String]) -> Result<(), Failure> {
    for request in requests(action, files).map_err(Failure::Unfit)? {
        let sent = match &request {
            Request::Files { files, .. } => files.len() as u64,
            _ => 0,
        };
        match call(endpoint, &request) {
            Ok(Response::Taken { files: taken }) if taken == sent => {}
            Ok(Response::Refused(_)) => return Err(Failure::Refused),
            Ok(_) => return Err(Failure::Failed),
            Err(IpcError::NoPanel) => return Err(Failure::NoPanel),
            Err(_) => return Err(Failure::Failed),
        }
    }
    Ok(())
}

/// One request and its answer. A helper may have to wait its turn behind
/// the helpers of the other files of the selection, so it is more patient
/// than the helpers of the AI tools.
fn call(endpoint: &str, request: &Request) -> Result<Response, IpcError> {
    let link = client::open(endpoint, Instant::now() + Duration::from_millis(CONNECT_MS))?;
    let answer_by = Instant::now() + Duration::from_millis(ANSWER_MS);
    link.send(request, answer_by)?;
    link.receive(answer_by)
}

/// The requests that carry `files`, in order, each small enough for one
/// message. A single path that fills a message on its own is too long.
fn requests(action: Target, files: &[String]) -> Result<Vec<Request>, Unfit> {
    let request = |files: Vec<String>| Request::Files { action, files };
    // What a request weighs before any file is in it. Every file adds its
    // own text and a comma.
    let empty = request(Vec::new()).to_bytes().len();
    let mut all = Vec::new();
    let mut batch = Vec::new();
    let mut size = empty;
    for file in files {
        let weight = json::to_compact(&Value::from(file.as_str())).len() + 1;
        if empty + weight > FRAME_MAX_BYTES {
            return Err(Unfit::TooLong);
        }
        if size + weight > FRAME_MAX_BYTES {
            all.push(request(std::mem::take(&mut batch)));
            size = empty;
        }
        batch.push(file.clone());
        size += weight;
    }
    if !batch.is_empty() {
        all.push(request(batch));
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc;

    use super::*;
    use crate::ipc::server::{Server, listen};

    fn files_of(request: &Request) -> &[String] {
        match request {
            Request::Files { files, .. } => files,
            other => panic!("unexpected {other:?}"),
        }
    }

    /// An endpoint no other test and no real panel uses.
    fn unique_endpoint(tag: &str) -> String {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        format!(
            r"\\.\pipe\Notch.UnitTest.Handover.{tag}.{}.{number}",
            std::process::id()
        )
    }

    #[test]
    fn a_short_list_is_one_request_and_no_files_are_none() {
        let files = [r"C:\a b.txt".to_owned(), r"C:\c.txt".to_owned()];
        let all = requests(Target::Phone, &files).unwrap();
        assert_eq!(
            all,
            [Request::Files {
                action: Target::Phone,
                files: files.to_vec(),
            }]
        );
        assert_eq!(requests(Target::Phone, &[]), Ok(Vec::new()));
    }

    #[test]
    fn a_long_list_is_cut_into_requests_that_each_fit_a_message() {
        // Letters that take three bytes each, and backslashes that take
        // two once they are written down.
        let files: Vec<String> = (0..1_500)
            .map(|number| {
                format!(
                    "C:\\map\\\u{20ac}\u{4e2d}\\{number} {}.txt",
                    "x".repeat(120)
                )
            })
            .collect();
        let all = requests(Target::Keep, &files).unwrap();

        assert!(all.len() > 1);
        for request in &all {
            assert!(request.to_bytes().len() <= FRAME_MAX_BYTES);
            assert!(!files_of(request).is_empty());
        }
        let back: Vec<String> = all.iter().flat_map(|r| files_of(r).to_vec()).collect();
        assert_eq!(back, files);
        // A request ends only where the next file would not fit.
        let next = &files_of(&all[1])[0];
        let weight = json::to_compact(&Value::from(next.as_str())).len() + 2;
        assert!(all[0].to_bytes().len() + weight > FRAME_MAX_BYTES);
    }

    #[test]
    fn a_path_that_fills_a_message_on_its_own_is_too_long() {
        let long = format!(r"C:\{}", "\u{4e2d}".repeat(FRAME_MAX_BYTES / 3));
        let files = [r"C:\a.txt".to_owned(), long];
        assert_eq!(requests(Target::Keep, &files), Err(Unfit::TooLong));
    }

    #[test]
    fn without_a_panel_nothing_is_delivered_and_the_helper_knows_at_once() {
        let endpoint = unique_endpoint("nobody");
        let started = Instant::now();
        let files = [r"C:\a.txt".to_owned()];
        assert_eq!(
            deliver(&endpoint, Target::Keep, &files),
            Err(Failure::NoPanel)
        );
        assert!(started.elapsed() < Duration::from_millis(CONNECT_MS));
    }

    #[test]
    fn files_reach_a_panel_and_its_answer_decides_how_it_went() {
        let endpoint = unique_endpoint("panel");
        let (seen, requests) = mpsc::channel();
        let _server = Server::spawn(listen(&endpoint).unwrap(), move |request| {
            let response = match &request {
                Request::Files {
                    action: Target::Keep,
                    files,
                } => Response::Taken {
                    files: files.len() as u64,
                },
                // A panel that lost count.
                Request::Files {
                    action: Target::Convert,
                    ..
                } => Response::Taken { files: 0 },
                Request::Files { .. } => Response::Refused("No.".to_owned()),
                _ => Response::Done,
            };
            let _ = seen.send(request);
            response
        })
        .unwrap();

        let files = [r"C:\a b.txt".to_owned(), "C:\\caf\u{e9}.png".to_owned()];
        assert_eq!(deliver(&endpoint, Target::Keep, &files), Ok(()));
        assert_eq!(
            requests.recv().unwrap(),
            Request::Files {
                action: Target::Keep,
                files: files.to_vec(),
            }
        );
        assert_eq!(
            deliver(&endpoint, Target::Convert, &files),
            Err(Failure::Failed)
        );
        assert_eq!(
            deliver(&endpoint, Target::Phone, &files),
            Err(Failure::Refused)
        );
    }
}
