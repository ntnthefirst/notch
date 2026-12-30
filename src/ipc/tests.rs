use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::server::{Call, NO_TIME, NOT_A_REQUEST, Server, forward, listen};
use super::*;
use crate::ai::Tool;
use crate::ai::hub::{Batch, Change, Client, SessionReport};
use crate::platform::pipe;
use crate::shelf::targets::Target;
use crate::theme::ai as limits;

const AMPLE: Duration = Duration::from_secs(5);

/// An endpoint no other test and no real panel uses.
fn unique_endpoint(tag: &str) -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    format!(
        r"\\.\pipe\Notch.UnitTest.Ipc.{tag}.{}.{number}",
        std::process::id()
    )
}

fn client(id: &str) -> Client {
    Client {
        id: id.to_owned(),
        tool: Some(Tool::ClaudeCode),
        cwd: String::new(),
    }
}

fn report(session: &str) -> Request {
    Request::Session(SessionReport {
        tool: Some(Tool::ClaudeCode),
        session: session.to_owned(),
        cwd: r"C:\code\notch".to_owned(),
        change: Change::Prompt,
        message: Some("hallo".to_owned()),
    })
}

/// A server that answers every question about question `n` with `Asked n`,
/// and passes every request it saw on to the test.
fn echo_server(endpoint: &str) -> (Server, mpsc::Receiver<Request>) {
    let (seen, requests) = mpsc::channel();
    let server = Server::spawn(listen(endpoint).unwrap(), move |request| {
        let response = match &request {
            Request::Outcome { question, .. } => Response::Asked {
                question: *question,
            },
            _ => Response::Done,
        };
        let _ = seen.send(request);
        response
    })
    .unwrap();
    (server, requests)
}

fn raw_exchange(endpoint: &str, bytes: &[u8]) -> Result<Response, IpcError> {
    let pipe = pipe::connect(endpoint, AMPLE).unwrap();
    pipe.write(bytes, AMPLE).unwrap();
    let mut stream = Timed::new(&pipe, Instant::now() + AMPLE);
    let answer = frame::read(&mut stream)?;
    Response::from_bytes(&answer).ok_or(IpcError::Broken)
}

#[test]
fn the_endpoint_is_a_pipe_of_the_profile_and_the_session() {
    assert_eq!(endpoint_in("Notch.Ipc", 3), r"\\.\pipe\Notch.Ipc.3");
    let profile = Profile::user(Path::new(r"C:\Users\someone\AppData\Local"));
    let endpoint = endpoint(&profile);
    assert!(endpoint.starts_with(r"\\.\pipe\Notch.Ipc."), "{endpoint}");
}

#[test]
fn a_request_gets_its_answer() {
    let endpoint = unique_endpoint("call");
    let (_server, requests) = echo_server(&endpoint);
    let request = Request::Outcome {
        client: client("mcp-1"),
        question: 41,
    };
    assert_eq!(
        client::call(&endpoint, &request),
        Ok(Response::Asked { question: 41 })
    );
    assert_eq!(requests.recv_timeout(AMPLE).unwrap(), request);
}

#[test]
fn files_go_over_the_pipe_of_the_user_and_get_their_own_answer() {
    let endpoint = unique_endpoint("files");
    let (seen, requests) = mpsc::channel();
    let _server = Server::spawn(listen(&endpoint).unwrap(), move |request| {
        let response = match &request {
            Request::Files { files, .. } => Response::Taken {
                files: files.len() as u64,
            },
            _ => Response::Done,
        };
        let _ = seen.send(request);
        response
    })
    .unwrap();
    let request = Request::Files {
        action: Target::Convert,
        files: vec![
            r"C:\Mijn documenten\plan 2.pdf".to_owned(),
            "D:\\caf\u{e9}\\foto.png".to_owned(),
        ],
    };

    // The call connects only to a pipe that the signed-in user owns:
    // `pipe::connect` turns any other down before a byte is sent.
    assert_eq!(
        client::call(&endpoint, &request),
        Ok(Response::Taken { files: 2 })
    );
    assert_eq!(requests.recv_timeout(AMPLE).unwrap(), request);
    assert!(request.wants_answer());
}

#[test]
fn without_a_panel_a_call_fails_at_once_and_says_so() {
    let started = Instant::now();
    let request = Request::ListWidgets {
        client: client("mcp-1"),
    };
    let error = client::call(&unique_endpoint("nobody"), &request).unwrap_err();
    assert_eq!(error, IpcError::NoPanel);
    assert!(started.elapsed() < Duration::from_millis(500));
    assert_eq!(
        error.sentence(),
        "Notch is not running. Start Notch and try again."
    );
}

#[test]
fn a_report_is_delivered_without_waiting_for_an_answer() {
    let endpoint = unique_endpoint("report");
    let (_server, requests) = echo_server(&endpoint);
    let link = client::open(&endpoint, Instant::now() + AMPLE).unwrap();
    link.send(&report("s1"), Instant::now() + AMPLE).unwrap();
    // The hook is gone before the panel has even looked at the report.
    drop(link);
    assert_eq!(requests.recv_timeout(AMPLE).unwrap(), report("s1"));

    // And the server is ready for the next helper.
    let next = Request::Bye {
        client: client("mcp-1"),
    };
    assert_eq!(client::call(&endpoint, &next), Ok(Response::Done));
}

#[test]
fn many_helpers_in_a_row_and_at_once_are_all_served() {
    let endpoint = unique_endpoint("many");
    let (_server, requests) = echo_server(&endpoint);
    let helpers: Vec<_> = (0..4_u64)
        .map(|helper| {
            let endpoint = endpoint.clone();
            thread::spawn(move || {
                for step in 0..10 {
                    let question = helper * 100 + step;
                    let request = Request::Outcome {
                        client: client("mcp-1"),
                        question,
                    };
                    let link = client::open(&endpoint, Instant::now() + AMPLE).unwrap();
                    link.send(&request, Instant::now() + AMPLE).unwrap();
                    let answer = link.receive(Instant::now() + AMPLE).unwrap();
                    assert_eq!(answer, Response::Asked { question });
                }
            })
        })
        .collect();
    for helper in helpers {
        helper.join().unwrap();
    }
    assert_eq!(requests.try_iter().count(), 40);
}

#[test]
fn a_message_that_is_not_a_request_is_refused_and_not_passed_on() {
    let endpoint = unique_endpoint("garbage");
    let (_server, requests) = echo_server(&endpoint);
    for garbage in [
        &b"{}"[..],
        b"not json",
        b"",
        br#"{"v":1,"kind":"format_disk"}"#,
    ] {
        let mut framed = Vec::new();
        frame::write(&mut framed, garbage).unwrap();
        assert_eq!(
            raw_exchange(&endpoint, &framed),
            Ok(Response::Refused(NOT_A_REQUEST.to_owned()))
        );
    }
    assert!(requests.try_recv().is_err());
}

#[test]
fn a_frame_that_claims_too_much_ends_the_turn_without_an_answer() {
    let endpoint = unique_endpoint("huge");
    let (_server, requests) = echo_server(&endpoint);
    let header = u32::MAX.to_le_bytes();
    assert_eq!(raw_exchange(&endpoint, &header), Err(IpcError::Broken));
    assert!(requests.try_recv().is_err());
    // The next helper is served as if nothing happened.
    let next = Request::Bye {
        client: client("mcp-1"),
    };
    assert_eq!(client::call(&endpoint, &next), Ok(Response::Done));
}

#[test]
fn a_helper_that_says_nothing_holds_the_server_up_only_briefly() {
    let endpoint = unique_endpoint("silent");
    let (_server, _requests) = echo_server(&endpoint);
    let silent = pipe::connect(&endpoint, AMPLE).unwrap();
    // Only one helper is served at a time: the next one waits until the
    // server has given up on the silent one.
    let started = Instant::now();
    let next = Request::Bye {
        client: client("mcp-1"),
    };
    let link = client::open(&endpoint, Instant::now() + AMPLE).unwrap();
    link.send(&next, Instant::now() + AMPLE).unwrap();
    assert_eq!(link.receive(Instant::now() + AMPLE), Ok(Response::Done));
    assert!(started.elapsed() < Duration::from_millis(4 * limits::SERVER_IO_MS));
    drop(silent);
}

#[test]
fn an_endpoint_has_one_server_and_is_free_again_when_it_stops() {
    let endpoint = unique_endpoint("one");
    let (server, _requests) = echo_server(&endpoint);
    assert_eq!(listen(&endpoint).unwrap_err(), IpcError::Foreign);

    drop(server);
    let request = Request::ListWidgets {
        client: client("mcp-1"),
    };
    assert_eq!(client::call(&endpoint, &request), Err(IpcError::NoPanel));
    let (_again, _requests) = echo_server(&endpoint);
    assert_eq!(client::call(&endpoint, &request), Ok(Response::Done));
}

#[test]
fn requests_can_be_answered_on_another_thread() {
    let endpoint = unique_endpoint("forward");
    let (calls, inbox) = mpsc::channel::<Call>();
    let (woken, wakes) = mpsc::channel();
    let answer = forward(calls, move || {
        let _ = woken.send(());
    });
    let _server = Server::spawn(listen(&endpoint).unwrap(), answer).unwrap();

    // Stands in for the window thread: woken per request, it answers.
    let window = thread::spawn(move || {
        for _ in 0..3 {
            wakes.recv_timeout(AMPLE).unwrap();
            let call = inbox.try_recv().unwrap();
            let Request::ReadEvents { max, .. } = call.request else {
                panic!("unexpected request");
            };
            call.answer(Response::Events(Batch {
                events: Vec::new(),
                missed: u64::from(max),
            }));
        }
    });
    for max in [1, 2, 3] {
        let request = Request::ReadEvents {
            client: client("mcp-1"),
            max,
        };
        let expected = Response::Events(Batch {
            events: Vec::new(),
            missed: u64::from(max),
        });
        assert_eq!(client::call(&endpoint, &request), Ok(expected));
    }
    window.join().unwrap();
}

#[test]
fn a_request_nobody_answers_is_refused_instead_of_left_hanging() {
    let endpoint = unique_endpoint("dropped");
    let (calls, inbox) = mpsc::channel::<Call>();
    let _server = Server::spawn(listen(&endpoint).unwrap(), forward(calls, || {})).unwrap();
    let dropper = thread::spawn(move || drop(inbox.recv_timeout(AMPLE).unwrap()));
    let request = Request::ListWidgets {
        client: client("mcp-1"),
    };
    let refused = Ok(Response::Refused(NO_TIME.to_owned()));
    assert_eq!(client::call(&endpoint, &request), refused);
    dropper.join().unwrap();
    // The other thread is gone for good now; requests are still answered.
    assert_eq!(client::call(&endpoint, &request), refused);
}

#[test]
fn every_error_has_a_sentence() {
    for error in [
        IpcError::NoPanel,
        IpcError::TimedOut,
        IpcError::Foreign,
        IpcError::Broken,
        IpcError::TooLarge,
    ] {
        assert!(error.sentence().ends_with('.'));
    }
}
