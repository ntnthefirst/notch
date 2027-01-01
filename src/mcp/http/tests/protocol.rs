//! What a client with the key gets to hear.

use super::*;

#[test]
fn a_client_says_hello_lists_the_tools_and_shows_a_notice() {
    let fixture = Fixture::start();
    let hello = fixture.raw(&fixture.request("POST", &[], HELLO));
    assert_eq!(hello.status, 200);
    let version = hello.json();
    let version = version.lookup("result.protocolVersion");
    assert_eq!(version.and_then(Value::as_str), Some("2025-11-25"));
    let name = hello.header("Mcp-Session-Id").unwrap();
    assert_eq!(name.len(), 32);

    let ready = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    let accepted = fixture.post(&name, ready);
    assert_eq!((accepted.status, accepted.body.as_str()), (202, ""));

    let list = fixture.post(&name, r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
    let same = crate::mcp::tools::list();
    assert_eq!(list.json().get("result"), Some(&same));

    let notify = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call",
        "params":{"name":"notify","arguments":{"title":"Klaar"}}}"#;
    let shown = fixture.post(&name, notify);
    assert_eq!(shown.status, 200);
    assert_eq!(
        shown.header("Content-Type").as_deref(),
        Some("application/json")
    );
    let desk = fixture.desk.lock().unwrap();
    assert_eq!(desk.hub.notices(0)[0].title, "Klaar");
}

#[test]
fn a_question_is_a_stream_that_ends_with_the_answer() {
    let fixture = Fixture::start();
    let name = fixture.hello();
    let mut stream = fixture.connect();
    stream
        .write_all(&fixture.in_session(&name, BOTH, ASK))
        .unwrap();
    // The client hears something before the user has answered.
    let mut first = [0_u8; 15];
    stream.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"HTTP/1.1 200 OK");
    thread::sleep(Duration::from_millis(60));
    fixture.answer();

    let answer = Answer::read(&mut stream);
    assert_eq!(
        answer.header("Content-Type").as_deref(),
        Some("text/event-stream")
    );
    assert!(answer.body.matches(": waiting").count() > 1);
    let events = answer.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].get("id").and_then(Value::as_str), Some("q1"));
    assert!(text_of(&events[0]).contains("Ja"));
    assert!(!fixture.kinds().contains(&"withdraw"));
}

#[test]
fn a_client_without_streams_gets_its_answer_in_one_piece() {
    let fixture = Fixture::start();
    let name = fixture.hello();
    let mut stream = fixture.connect();
    let request = fixture.in_session(&name, "application/json", ASK);
    stream.write_all(&request).unwrap();
    fixture.answer();
    let answer = Answer::read(&mut stream);
    assert!(text_of(&answer.json()).contains("Ja"));
}

#[test]
fn whoever_hangs_up_takes_the_question_back() {
    let fixture = Fixture::start();
    let name = fixture.hello();
    let mut stream = fixture.connect();
    stream
        .write_all(&fixture.in_session(&name, BOTH, ASK))
        .unwrap();
    fixture.wait_for("outcome");
    drop(stream);
    fixture.wait_for("withdraw");
    assert!(fixture.desk.lock().unwrap().hub.questions(0).is_empty());
}

#[test]
fn a_cancelled_question_goes_away_and_the_rest_goes_on() {
    let fixture = Fixture::start();
    let name = fixture.hello();
    let mut stream = fixture.connect();
    stream
        .write_all(&fixture.in_session(&name, BOTH, ASK))
        .unwrap();
    fixture.wait_for("outcome");
    let cancel = r#"{"jsonrpc":"2.0","method":"notifications/cancelled",
        "params":{"requestId":"q1"}}"#;
    assert_eq!(fixture.post(&name, cancel).status, 202);
    assert!(Answer::read(&mut stream).events().is_empty());
    fixture.wait_for("withdraw");
    assert_eq!(fixture.post(&name, PING).status, 200);
}

#[test]
fn a_session_ends_when_the_client_says_so() {
    let fixture = Fixture::start();
    let name = fixture.hello();
    let named = [format!("Mcp-Session-Id: {name}")];
    assert_eq!(
        fixture.raw(&fixture.request("DELETE", &named, "")).status,
        200
    );
    assert_eq!(fixture.kinds(), ["bye"]);
    assert_eq!(
        fixture.raw(&fixture.request("DELETE", &named, "")).status,
        404
    );
    assert_eq!(fixture.raw(&fixture.request("DELETE", &[], "")).status, 400);

    // The client knows from this that it has to say hello again.
    let gone = fixture.post(&name, PING);
    assert_eq!(gone.status, 404);
    let gone = gone.json();
    assert_eq!(
        gone.lookup("error.code").and_then(Value::as_i64),
        Some(-32_001)
    );
    assert_eq!(gone.get("id").and_then(Value::as_str), Some("p"));
}

#[test]
fn two_clients_have_sessions_of_their_own() {
    let fixture = Fixture::start();
    let (one, other) = (fixture.hello(), fixture.hello());
    assert_ne!(one, other);
    let named = [format!("Mcp-Session-Id: {one}")];
    fixture.raw(&fixture.request("DELETE", &named, ""));
    assert_eq!(fixture.post(&one, PING).status, 404);
    assert_eq!(fixture.post(&other, PING).status, 200);
}

#[test]
fn messages_that_make_no_sense_are_answered_as_such() {
    let fixture = Fixture::start();
    let name = fixture.hello();
    for bad in ["", "{", "[]", r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#] {
        let answer = fixture.post(&name, bad);
        assert_eq!(answer.status, 400, "{bad}");
        assert!(answer.json().get("error").is_some(), "{bad}");
    }
    let mut garbled = fixture.in_session(&name, BOTH, "xx");
    let end = garbled.len() - 1;
    garbled[end] = 0xFF;
    assert_eq!(fixture.raw(&garbled).status, 400);

    // A hello without a version opens nothing.
    let hello = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
    let answer = fixture.raw(&fixture.request("POST", &[], hello));
    assert!(answer.json().get("error").is_some());
    assert_eq!(answer.header("Mcp-Session-Id"), None);
    // Without a hello nothing is answered.
    assert_eq!(fixture.raw(&fixture.request("POST", &[], PING)).status, 400);
}

#[test]
fn a_new_key_shuts_everybody_out_at_once() {
    let fixture = Fixture::start();
    let name = fixture.hello();
    let mut stream = fixture.connect();
    stream
        .write_all(&fixture.in_session(&name, BOTH, ASK))
        .unwrap();
    fixture.wait_for("outcome");
    let new = Key::random().unwrap();
    fixture.server.change_key(new.clone());
    assert!(Answer::read(&mut stream).events().is_empty());
    fixture.wait_for("bye");
    assert_eq!(fixture.post(&name, PING).status, 401);

    let fixture = Fixture {
        key: new,
        ..fixture
    };
    assert_eq!(fixture.post(&name, PING).status, 404);
    fixture.hello();
}

#[test]
fn stopping_frees_the_port_and_says_goodbye() {
    let fixture = Fixture::start();
    fixture.hello();
    let port = fixture.server.port();
    let Fixture { server, desk, .. } = fixture;
    drop(server);
    assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok());
    let started = Instant::now();
    while !matches!(desk.lock().unwrap().asked.last(), Some(Request::Bye { .. })) {
        assert!(started.elapsed() < LONG);
        thread::sleep(Duration::from_millis(2));
    }
}
