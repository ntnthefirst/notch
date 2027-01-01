//! Who does not get in, and what a client cannot do to the endpoint.

use super::*;

/// A hello as somebody sends it, with these lines in the head.
fn knock(fixture: &Fixture, headers: &[&str]) -> Answer {
    let text = format!(
        "POST /mcp HTTP/1.1\r\n{}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n{HELLO}",
        headers.join("\r\n"),
        HELLO.len()
    );
    fixture.raw(text.as_bytes())
}

#[test]
fn a_wrong_key_host_or_origin_gets_a_status_and_nothing_else() {
    let fixture = Fixture::start();
    let host = format!("Host: 127.0.0.1:{}", fixture.server.port());
    let right = format!("Authorization: {}", fixture.key.bearer());
    let wrong = format!("Authorization: Bearer {}", "a5".repeat(32));
    let cases: [(&[&str], u16); 7] = [
        (&[&host, &right], 200),
        (&[&host], 401),
        (&[&host, &wrong], 401),
        (&["Host: evil.example", &right], 403),
        (&["Host: 127.0.0.1", &right], 403),
        (&[&host, &right, "Origin: https://evil.example"], 403),
        (&[&host, &right, "Origin: null"], 403),
    ];
    for (headers, status) in cases {
        let answer = knock(&fixture, headers);
        assert_eq!(answer.status, status, "{headers:?}");
        assert!(!answer.head.to_lowercase().contains("access-control"));
        if status != 200 {
            assert!(answer.body.is_empty(), "{headers:?}");
            assert_eq!(answer.header("Mcp-Session-Id"), None);
        }
    }
    assert!(fixture.desk.lock().unwrap().asked.is_empty());
}

#[test]
fn only_this_pc_can_knock() {
    let listener = listen(0).unwrap();
    assert!(listener.local_addr().unwrap().ip().is_loopback());
    assert_eq!(address(47_600), "http://127.0.0.1:47600/mcp");
}

#[test]
fn a_stream_of_its_own_is_not_offered() {
    let fixture = Fixture::start();
    let accept = ["Accept: text/event-stream".to_owned()];
    let answer = fixture.raw(&fixture.request("GET", &accept, ""));
    assert_eq!(answer.status, 405);
    assert_eq!(answer.header("Allow").as_deref(), Some("POST, DELETE"));
}

#[test]
fn a_newer_protocol_is_refused_without_a_word() {
    // From an empty refusal a client knows to try the older hello.
    let fixture = Fixture::start();
    let newer = ["MCP-Protocol-Version: 2026-07-28".to_owned()];
    let answer = fixture.raw(&fixture.request("POST", &newer, PING));
    assert_eq!((answer.status, answer.body.as_str()), (400, ""));
}

#[test]
fn too_much_is_refused_before_it_is_read() {
    let fixture = Fixture::start();
    let start = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: {}\r\n\
         Content-Type: application/json\r\n",
        fixture.server.port(),
        fixture.key.bearer()
    );
    let most = crate::theme::ai::MCP_LINE_MAX_BYTES;
    let big = format!("{start}Content-Length: {}\r\n\r\n", most + 1);
    assert_eq!(fixture.raw(big.as_bytes()).status, 413);
    let long = format!("{start}X-Long: {}\r\n\r\n", "x".repeat(20_000));
    assert_eq!(fixture.raw(long.as_bytes()).status, 431);
    let many = format!("{start}{}\r\n", "X-Many: x\r\n".repeat(100));
    assert_eq!(fixture.raw(many.as_bytes()).status, 431);
    let pieces = format!("{start}Transfer-Encoding: chunked\r\n\r\n");
    assert_eq!(fixture.raw(pieces.as_bytes()).status, 501);
    assert_eq!(fixture.raw(b"\x16\x03\x01\x02\x00").status, 400);

    // The largest message that is allowed does get through.
    let name = fixture.hello();
    let full = format!("{PING}{}", " ".repeat(most - PING.len()));
    assert_eq!(fixture.post(&name, &full).status, 200);
}

#[test]
fn a_slow_client_is_cut_off_and_keeps_nobody_waiting() {
    let fixture = Fixture::with_request_time(Duration::from_millis(300));
    let mut silent = fixture.connect();
    let mut half = fixture.connect();
    half.write_all(b"POST /mcp HTTP/1.1\r\nHost: ").unwrap();
    let mut short = fixture.connect();
    let mut request = fixture.request("POST", &[], HELLO);
    request.pop();
    short.write_all(&request).unwrap();

    fixture.hello();
    for slow in [&mut silent, &mut half, &mut short] {
        assert_eq!(Answer::read(slow).status, 0);
    }
}

#[test]
fn a_request_in_small_pieces_is_still_one_request() {
    let fixture = Fixture::start();
    let mut stream = fixture.connect();
    for piece in fixture.request("POST", &[], HELLO).chunks(40) {
        stream.write_all(piece).unwrap();
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(Answer::read(&mut stream).status, 200);
}

#[test]
fn more_connections_than_there_is_room_for_are_sent_away() {
    let fixture = Fixture::start();
    let open: Vec<TcpStream> = (0..limits::CONNECTIONS_MAX)
        .map(|_| fixture.connect())
        .collect();
    let started = Instant::now();
    while fixture.server.shared.connections.load(Ordering::Acquire) < open.len() {
        assert!(started.elapsed() < LONG);
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(Answer::read(&mut fixture.connect()).status, 503);
    drop(open);
    while fixture.server.shared.connections.load(Ordering::Acquire) > 0 {
        assert!(started.elapsed() < LONG);
        thread::sleep(Duration::from_millis(2));
    }
    fixture.hello();
}

#[test]
fn a_port_that_is_taken_makes_way_for_the_next_free_one() {
    let taken = listen(0).unwrap();
    let port = taken.local_addr().unwrap().port();
    let other = listen(port).unwrap().local_addr().unwrap();
    assert_ne!(other.port(), port);
    assert!(other.ip().is_loopback());
    let range = limits::DEFAULT_PORT..limits::DEFAULT_PORT + limits::PORTS_TRIED;
    assert!(range.contains(&other.port()));
}
