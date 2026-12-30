//! What a stranger or a broken client does, and how sharing ends.

use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::mpsc;
use std::time::Duration;

use super::{Fixture, KIB, LOOPBACK, PATIENCE, eventually, noise, parse, read_all, roomy};
use crate::phone::server::{Config, Server, StartError};
use crate::phone::session::{Event, Limits, StopReason};
use crate::phone::token::Token;
use crate::platform::scratch::Scratch;
use crate::strings::{Lang, Text};

#[test]
fn a_wrong_token_gets_nothing() {
    let fixture = Fixture::start("wrong-token", roomy());
    let wrong = Token::from_random([0x42; 16]);
    let wrong = wrong.as_str();
    let real = &fixture.token;
    let requests = [
        "GET / HTTP/1.1\r\nHost: t\r\n\r\n".to_owned(),
        "GET /files HTTP/1.1\r\nHost: t\r\n\r\n".to_owned(),
        "GET /favicon.ico HTTP/1.1\r\nHost: t\r\n\r\n".to_owned(),
        format!("GET /{wrong}/ HTTP/1.1\r\nHost: t\r\n\r\n"),
        format!("GET /{wrong}/files HTTP/1.1\r\nHost: t\r\n\r\n"),
        format!("GET /{wrong}/file/0 HTTP/1.1\r\nHost: t\r\n\r\n"),
        format!("GET /{real} HTTP/1.1\r\nHost: t\r\n\r\n"),
        format!("GET /{}/ HTTP/1.1\r\nHost: t\r\n\r\n", &real[..20]),
        format!("GET /x/../{real}/ HTTP/1.1\r\nHost: t\r\n\r\n"),
        format!(
            "POST /{wrong}/upload?name=a.txt HTTP/1.1\r\nHost: t\r\nContent-Length: 4\r\n\r\ndata"
        ),
        "POST /upload?name=a.txt HTTP/1.1\r\nHost: t\r\nContent-Length: 4\r\n\r\ndata".to_owned(),
    ];
    for request in requests {
        let response = fixture.send(request.as_bytes());
        let line = request.lines().next().unwrap();
        assert_eq!(response.status, 404, "{line}");
        // No detail: not a byte of body, and the same head every time.
        assert!(response.body.is_empty(), "{line}");
        assert!(
            response
                .head
                .starts_with("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n")
        );
    }
    assert!(fixture.received_names().is_empty());
    assert!(fixture.events().is_empty());
}

/// Sends each request and expects its status, with nothing else.
fn expect_statuses(fixture: &Fixture, cases: &[(String, u16)]) {
    for (request, status) in cases {
        let response = fixture.send(request.as_bytes());
        let shown: String = request.chars().take(40).collect();
        assert_eq!(response.status, *status, "{shown:?}");
        assert!(response.body.is_empty(), "{shown:?}");
    }
    assert!(fixture.received_names().is_empty());
    // The server is still fine after all that.
    assert_eq!(fixture.get("/files").status, 200);
}

#[test]
fn malformed_requests_get_a_short_status() {
    let fixture = Fixture::start("malformed", roomy());
    let token = &fixture.token;
    let upload = format!("POST /{token}/upload");
    let cases = [
        ("hello\r\n\r\n".to_owned(), 400),
        (format!("GET /{token}/ HTTP/1.1\r\n\r\n"), 400),
        (format!("GET /{token}/ HTTP/1.0\r\nHost: t\r\n\r\n"), 505),
        (
            format!("DELETE /{token}/file/0 HTTP/1.1\r\nHost: t\r\n\r\n"),
            405,
        ),
        (
            format!("POST /{token}/ HTTP/1.1\r\nHost: t\r\nContent-Length: 0\r\n\r\n"),
            405,
        ),
        (format!("{upload} HTTP/1.1\r\nHost: t\r\n\r\n"), 411),
        (
            format!("{upload} HTTP/1.1\r\nHost: t\r\nTransfer-Encoding: chunked\r\n\r\n"),
            501,
        ),
        (
            format!("{upload}?name=%zz HTTP/1.1\r\nHost: t\r\nContent-Length: 1\r\n\r\nx"),
            400,
        ),
    ];
    expect_statuses(&fixture, &cases);

    // The first bytes of an encrypted connection, as a phone sends them
    // when it tries https on this port.
    let response = fixture.send(b"\x16\x03\x01\x02\x00\x01\x00\x01\xfc\x03\x03");
    assert_eq!(response.status, 400);
}

#[test]
fn oversized_requests_get_a_short_status() {
    let fixture = Fixture::start("oversized", roomy());
    let token = &fixture.token;
    let huge_header = format!(
        "GET /{token}/ HTTP/1.1\r\nHost: t\r\nX-Big: {}\r\n\r\n",
        "h".repeat(20 * KIB)
    );
    let many_headers = format!(
        "GET /{token}/ HTTP/1.1\r\nHost: t\r\n{}\r\n",
        "X-H: v\r\n".repeat(100)
    );
    let long_path = format!(
        "GET /{token}/{} HTTP/1.1\r\nHost: t\r\n\r\n",
        "p".repeat(6 * KIB)
    );
    let cases = [(huge_header, 431), (many_headers, 431), (long_path, 414)];
    expect_statuses(&fixture, &cases);
}

#[test]
fn file_and_session_size_limits_are_enforced() {
    let fixture = Fixture::start("size-limits", roomy());
    // Stating a size over the limit is refused before any body is read.
    let too_large = fixture.send(&fixture.upload_head("name=huge.bin", 1024 * KIB + 1));
    assert_eq!(too_large.status, 413);

    assert_eq!(
        fixture.upload("name=a.bin", &noise(1024 * KIB, 1)).status,
        201
    );
    // 512 KiB of the session total are left.
    let over_total = fixture.send(&fixture.upload_head("name=b.bin", 512 * KIB + 1));
    assert_eq!(over_total.status, 507);
    assert_eq!(
        fixture.upload("name=c.bin", &noise(512 * KIB, 2)).status,
        201
    );
    let full = fixture.send(&fixture.upload_head("name=d.bin", 1));
    assert_eq!(full.status, 507);

    assert_eq!(fixture.received_names(), ["a.bin", "c.bin"]);
    // Downloads are not held back by a full session.
    assert_eq!(fixture.get("/file/0").status, 200);
}

#[test]
fn connections_beyond_the_limit_are_refused() {
    let fixture = Fixture::start("connection-limit", roomy());
    // Four clients connect and say nothing.
    let mut silent: Vec<TcpStream> = (0..4).map(|_| fixture.connect()).collect();
    // The fifth is turned away at the door, before it has asked anything.
    let refused = parse(&read_all(&mut fixture.connect()));
    assert_eq!(refused.status, 503);
    assert!(refused.body.is_empty());

    // When one of them leaves, there is room again.
    drop(silent.pop());
    eventually("a place frees up", || {
        fixture.status_of("/files") == Some(200)
    });
}

#[test]
fn a_client_that_is_too_slow_with_its_request_is_cut_off() {
    let limits = Limits {
        head_timeout: Duration::from_millis(300),
        ..roomy()
    };
    let fixture = Fixture::start("slow-head", limits);
    let stream = fixture.connect();
    // A byte now and then, never finishing the head, for as long as the
    // server takes them. Sending more does not buy more time: the server
    // ends it while the client is still at it, which shows as a byte that
    // can no longer be sent.
    eventually("the slow client is cut off", || {
        (&stream).write_all(b"G").is_err()
    });
    // And the server still serves others. Each of them gets the same
    // short time for its request, which a busy computer can miss, so the
    // one that shows it is the first that is quick enough.
    eventually("the server serves others", || {
        fixture.status_of("/files") == Some(200)
    });
}

#[test]
fn a_broken_upload_leaves_nothing_behind() {
    let fixture = Fixture::start("broken-upload", roomy());
    let mut stream = fixture.connect();
    stream
        .write_all(&fixture.upload_head("name=half.bin", 100_000))
        .unwrap();
    stream.write_all(&noise(40_000, 5)).unwrap();
    // While it comes in, only the partial file exists.
    eventually("the partial file appears", || {
        fixture.received_names() == ["half.bin.part"]
    });

    drop(stream);
    eventually("the partial file is removed", || {
        fixture.received_names().is_empty()
    });
    assert!(fixture.events().is_empty());
    // The room it had reserved is free again.
    assert_eq!(
        fixture
            .upload("name=whole.bin", &noise(1024 * KIB, 6))
            .status,
        201
    );
}

#[test]
fn a_stalled_upload_is_cut_off_and_removed() {
    let limits = Limits {
        stall_timeout: Duration::from_millis(400),
        ..roomy()
    };
    let fixture = Fixture::start("stalled-upload", limits);
    let mut stream = fixture.connect();
    stream
        .write_all(&fixture.upload_head("name=stuck.bin", 100_000))
        .unwrap();
    stream.write_all(&noise(10_000, 5)).unwrap();
    eventually("the partial file appears", || {
        fixture.received_names() == ["stuck.bin.part"]
    });

    // The phone goes quiet but keeps the connection open, and waits for
    // the server to end it. The client running out of patience is not
    // such an end: that is the server still waiting.
    let mut byte = [0_u8; 1];
    let end = stream.read(&mut byte);
    let gave_up = matches!(
        &end,
        Err(error) if matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)
    );
    assert!(!gave_up, "the server kept waiting");
    assert!(matches!(end, Ok(0) | Err(_)));
    eventually("the partial file is removed", || {
        fixture.received_names().is_empty()
    });
    assert!(fixture.events().is_empty());
}

#[test]
fn sharing_stops_by_itself_when_idle() {
    let limits = Limits {
        idle_stop: Duration::from_millis(400),
        ..roomy()
    };
    // It started, or there would be no fixture. Whether it still runs is
    // not asked here: on a busy computer the time may already be up.
    let fixture = Fixture::start("idle-stop", limits);
    eventually("the session stops", || !fixture.server().is_running());
    // The owner is told by the thread that stopped it, a moment later.
    eventually("the owner is told", || !fixture.events().is_empty());
    assert_eq!(fixture.events(), [Event::Stopped(StopReason::Idle)]);
    eventually("the port is closed", || {
        TcpStream::connect_timeout(&fixture.address, PATIENCE).is_err()
    });
}

#[test]
fn closing_the_page_stops_sharing_at_once() {
    let fixture = Fixture::start("page-closed", roomy());
    assert_eq!(fixture.get("/files").status, 200);
    // A client that is in the middle of something when the page closes.
    let mut waiting = fixture.connect();
    waiting.write_all(b"GET /").unwrap();

    fixture.server().page_closed();
    assert!(!fixture.server().is_running());
    assert_eq!(fixture.events(), [Event::Stopped(StopReason::PageClosed)]);
    // It is cut off without an answer, or was turned away at the door if
    // the listener had not got to it yet. Either way it is not served.
    let answer = read_all(&mut waiting);
    assert!(answer.is_empty() || parse(&answer).status == 503);
    eventually("the port is closed", || {
        TcpStream::connect_timeout(&fixture.address, PATIENCE).is_err()
    });
    // Closing twice is fine and says nothing new.
    fixture.server().page_closed();
    assert_eq!(fixture.events().len(), 1);
}

#[test]
fn dropping_the_server_does_not_wait_for_a_client_that_stopped_reading() {
    let mut fixture = Fixture::start("drop-mid-transfer", roomy());
    // Far more than the socket buffers hold, so the server blocks sending.
    let large = fixture.scratch.path().join("offered").join("large.bin");
    std::fs::File::create(&large)
        .unwrap()
        .set_len(64 * 1024 * 1024)
        .unwrap();
    fixture.server().offer(vec![crate::phone::server::Offered {
        name: "large.bin".to_owned(),
        path: large,
    }]);

    let mut stream = fixture.connect();
    let request = format!("GET /{}/file/0 HTTP/1.1\r\nHost: t\r\n\r\n", fixture.token);
    stream.write_all(request.as_bytes()).unwrap();
    let mut start = [0_u8; 1024];
    stream.read_exact(&mut start).unwrap();
    assert_eq!(parse(&start).status, 200);
    // Give the server time to fill the buffers and block. Nothing fails
    // when it has not got that far: it is then dropped a little earlier
    // in the same transfer.
    std::thread::sleep(Duration::from_millis(300));

    // A stalled transfer is given far longer than this test waits, so a
    // drop that comes back did not wait for it.
    let server = fixture.server.take();
    let (done, dropped) = mpsc::channel();
    std::thread::spawn(move || {
        drop(server);
        let _ = done.send(());
    });
    assert!(
        dropped.recv_timeout(PATIENCE).is_ok(),
        "the drop waits for the client"
    );
    assert_eq!(fixture.events(), [Event::Stopped(StopReason::PageClosed)]);
}

#[test]
fn sharing_does_not_start_without_its_page() {
    let scratch = Scratch::new("no-page");
    let folder = scratch.path().join("received");
    let config = Config {
        bind: LOOPBACK,
        token: Token::from_random([1; 16]),
        receive_folder: folder.clone(),
        language: Lang::Nl,
        limits: roomy(),
        page_active: false,
    };
    let Err(error) = Server::start(config, Vec::new(), |_| {}) else {
        panic!("started without its page");
    };
    assert!(matches!(error, StartError::PageNotActive));
    assert_eq!(error.text(), Text::PhoneStartFailed);
    // It did not get as far as touching the disk.
    assert!(!folder.exists());
}

#[test]
fn a_folder_that_cannot_be_made_is_reported() {
    let scratch = Scratch::new("bad-folder");
    let in_the_way = scratch.path().join("file");
    std::fs::write(&in_the_way, b"not a folder").unwrap();
    let config = Config {
        bind: LOOPBACK,
        token: Token::from_random([1; 16]),
        receive_folder: in_the_way.join("received"),
        language: Lang::Nl,
        limits: roomy(),
        page_active: true,
    };
    let Err(error) = Server::start(config, Vec::new(), |_| {}) else {
        panic!("started without a folder");
    };
    assert!(matches!(error, StartError::Folder(_)));
    assert_eq!(error.text(), Text::PhoneFolderFailed);
    assert_eq!(std::fs::read(&in_the_way).unwrap(), b"not a folder");
}
