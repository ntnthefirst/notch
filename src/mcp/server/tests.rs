mod waits;

use super::*;
use crate::json;
use crate::mcp::answer::NOT_CONSENT;
use crate::theme::clock::SECOND_MS;

const CWD: &str = r"C:\code\notch";
const INIT: &str = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"claude-code","version":"2.1.0"}}}"#;
const ASK: &str = r#"{"jsonrpc":"2.0","id":"q1","method":"tools/call","params":{"name":"ask_user","arguments":{"question":"Doorgaan?","options":["Ja","Nee"],"timeout_seconds":30}}}"#;

fn server() -> Server {
    Server::new("mcp-test-1".to_owned(), CWD.to_owned())
}

fn ready() -> Server {
    let mut server = server();
    reply(server.handle_line(INIT));
    server
}

fn reply(step: Step) -> Value {
    match step {
        Step::Reply(line) => {
            assert!(!line.contains('\n'));
            json::parse(&line).unwrap()
        }
        other => panic!("no reply: {other:?}"),
    }
}

fn error_code(step: Step) -> i64 {
    let reply = reply(step);
    assert!(reply.get("result").is_none());
    reply.lookup("error.code").and_then(Value::as_i64).unwrap()
}

fn panel_call(step: Step) -> PanelCall {
    match step {
        Step::Call(call) => call,
        other => panic!("no call: {other:?}"),
    }
}

/// The text of a tool result and whether the call failed.
fn tool_text(reply: &Value) -> (String, bool) {
    let content = reply.lookup("result.content").and_then(Value::as_array);
    let block = &content.unwrap()[0];
    assert_eq!(block.get("type").and_then(Value::as_str), Some("text"));
    (
        block
            .get("text")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned(),
        reply
            .lookup("result.isError")
            .and_then(Value::as_bool)
            .unwrap(),
    )
}

fn settled_text(settled: Settled) -> (String, bool) {
    match settled {
        Settled::Reply(line) => tool_text(&json::parse(&line).unwrap()),
        Settled::Wait(_) => panic!("still waiting"),
    }
}

fn waiting(server: &mut Server, now_ms: u64) -> Waiting {
    let call = panel_call(server.handle_line(ASK));
    match call.settle(Ok(Response::Asked { question: 7 }), now_ms) {
        Settled::Wait(waiting) => waiting,
        Settled::Reply(line) => panic!("not waiting: {line}"),
    }
}

#[test]
fn the_handshake_names_the_server_and_offers_only_tools() {
    let mut server = server();
    let answer = reply(server.handle_line(INIT));
    assert_eq!(answer.get("id").and_then(Value::as_i64), Some(0));
    let result = answer.get("result").unwrap();
    assert_eq!(
        result.get("protocolVersion").and_then(Value::as_str),
        Some("2025-06-18")
    );
    assert_eq!(
        json::to_compact(result.get("capabilities").unwrap()),
        r#"{"tools":{}}"#
    );
    assert_eq!(
        result.lookup("serverInfo.name").and_then(Value::as_str),
        Some("notch")
    );
    assert!(result.get("instructions").and_then(Value::as_str).is_some());
    let note = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    assert!(matches!(server.handle_line(note), Step::Silent));
}

#[test]
fn a_known_version_is_echoed_and_an_unknown_one_gets_the_newest() {
    for (asked, given) in [
        ("2024-11-05", "2024-11-05"),
        ("2025-03-26", "2025-03-26"),
        ("2025-11-25", "2025-11-25"),
        ("1999-01-01", PROTOCOLS[0]),
        ("2099-01-01", PROTOCOLS[0]),
        ("", PROTOCOLS[0]),
    ] {
        let line = INIT.replace("2025-06-18", asked);
        let answer = reply(server().handle_line(&line));
        assert_eq!(
            answer
                .lookup("result.protocolVersion")
                .and_then(Value::as_str),
            Some(given)
        );
    }
    let without = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{}}"#;
    assert_eq!(
        error_code(server().handle_line(without)),
        rpc::INVALID_PARAMS
    );
    let wrong = INIT.replace("\"2025-06-18\"", "20250618");
    assert_eq!(
        error_code(server().handle_line(&wrong)),
        rpc::INVALID_PARAMS
    );
}

#[test]
fn before_the_handshake_only_ping_works() {
    let mut server = server();
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let answer = reply(server.handle_line(ping));
    assert_eq!(
        json::to_compact(&answer),
        r#"{"jsonrpc":"2.0","id":1,"result":{}}"#
    );

    let list = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
    assert_eq!(error_code(server.handle_line(list)), rpc::NOT_INITIALIZED);
    let notify = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"notify","arguments":{"title":"x"}}}"#;
    assert_eq!(error_code(server.handle_line(notify)), rpc::NOT_INITIALIZED);
    assert!(server.goodbye().is_none());
}

#[test]
fn methods_this_server_does_not_have_are_turned_down() {
    let mut server = ready();
    for method in [
        "resources/list",
        "resources/read",
        "prompts/list",
        "sampling/createMessage",
        "tools/run",
        "shutdown",
        "",
    ] {
        let line = format!(r#"{{"jsonrpc":"2.0","id":9,"method":"{method}","params":{{}}}}"#);
        assert_eq!(
            error_code(server.handle_line(&line)),
            rpc::METHOD_NOT_FOUND,
            "{method}"
        );
    }
    let unknown_note = r#"{"jsonrpc":"2.0","method":"notifications/roots/list_changed"}"#;
    assert!(matches!(server.handle_line(unknown_note), Step::Silent));
}

#[test]
fn the_tool_list_is_served_after_the_handshake() {
    let mut server = ready();
    let list = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{"cursor":"x"}}"#;
    let answer = reply(server.handle_line(list));
    let tools = answer
        .lookup("result.tools")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(tools.len(), tools::TOOLS.len());
}

#[test]
fn a_tool_call_becomes_a_request_from_the_client_that_shook_hands() {
    let mut server = ready();
    let line = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"notify","arguments":{"title":"Klaar"}}}"#;
    let call = panel_call(server.handle_line(line));
    let Request::Notify { client, title, .. } = call.request() else {
        panic!("not a notice");
    };
    assert_eq!(title, "Klaar");
    assert_eq!(client.id, "mcp-test-1");
    assert_eq!(client.tool, Some(Tool::ClaudeCode));
    assert_eq!(client.cwd, CWD);
    assert_eq!(
        settled_text(call.settle(Ok(Response::Shown { notice: 2 }), 0)),
        ("Shown as notice 2.".to_owned(), false)
    );
    assert_eq!(
        server.goodbye(),
        Some(Request::Bye {
            client: client_of(&server)
        })
    );
}

fn client_of(server: &Server) -> Client {
    server.client.clone()
}

#[test]
fn the_desktop_app_has_no_project_folder_and_a_stranger_has_no_tool() {
    let mut desktop = server();
    reply(desktop.handle_line(&INIT.replace("claude-code", "claude-ai")));
    assert_eq!(desktop.client.tool, Some(Tool::ClaudeDesktop));
    assert_eq!(desktop.client.cwd, "");

    let mut stranger = server();
    let nameless = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","clientInfo":7}}"#;
    reply(stranger.handle_line(nameless));
    assert_eq!(stranger.client.tool, None);
    assert_eq!(stranger.client.cwd, CWD);
}

#[test]
fn bad_calls_are_answered_without_bothering_the_panel() {
    let mut server = ready();
    let mut call = |params: &str| {
        let line = format!(r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{params}}}"#);
        server.handle_line(&line)
    };
    for params in [
        "{}",
        r#"{"name":7}"#,
        r#"{"name":"read_clipboard"}"#,
        r#"{"name":"read_file","arguments":{"path":"C:\\x"}}"#,
        r#"{"name":"notify","arguments":[]}"#,
        r#"{"name":"notify","arguments":"title"}"#,
        r#"{"name":"notify","arguments":null}"#,
    ] {
        assert_eq!(error_code(call(params)), rpc::INVALID_PARAMS, "{params}");
    }
    // Wrong arguments are the tool's mistake, told as a failed call.
    for params in [
        r#"{"name":"notify"}"#,
        r#"{"name":"notify","arguments":{}}"#,
        r#"{"name":"notify","arguments":{"title":"x","path":"C:\\x"}}"#,
        r#"{"name":"ask_user","arguments":{"question":"Q?","options":["a"]}}"#,
    ] {
        let (text, failed) = tool_text(&reply(call(params)));
        assert!(failed, "{params}");
        assert!(!text.is_empty());
    }
}

#[test]
fn a_call_that_cannot_reach_the_panel_fails_with_a_clear_sentence() {
    let mut server = ready();
    let line = r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"list_widgets"}}"#;
    let call = panel_call(server.handle_line(line));
    assert_eq!(
        settled_text(call.settle(Err(IpcError::NoPanel), 0)),
        (
            "Notch is not running. Start Notch and try again.".to_owned(),
            true
        )
    );
    let asked = panel_call(server.handle_line(ASK));
    let (text, failed) = settled_text(asked.settle(Err(IpcError::NoPanel), 0));
    assert!(failed && text.starts_with("Notch is not running"));
    let refused = panel_call(server.handle_line(ASK));
    let why = Response::Refused("Too many open questions.".to_owned());
    assert_eq!(
        settled_text(refused.settle(Ok(why), 0)),
        ("Too many open questions.".to_owned(), true)
    );
}

#[test]
fn a_cancelled_request_is_reported_by_its_id() {
    let mut server = ready();
    let cancel = r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"q1","reason":"user"}}"#;
    let Step::Cancelled(id) = server.handle_line(cancel) else {
        panic!("not cancelled");
    };
    assert_eq!(&id, waiting(&mut server, 0).id());
    for senseless in [
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled"}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":null}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":[1]}}"#,
    ] {
        assert!(matches!(server.handle_line(senseless), Step::Silent));
    }
}

#[test]
fn hostile_and_broken_lines_get_an_error_or_silence_and_never_a_panic() {
    let deep = format!("{}{}", "{\"a\":".repeat(5_000), "1");
    let wide = format!("[{}1]", "1,".repeat(50_000));
    let long_method = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"{}"}}"#,
        "m".repeat(100_000)
    );
    let nasty = [
        "",
        " ",
        "\u{feff}{}",
        "\0\0\0",
        "}{",
        "[[[[[[[[",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"notify\",\"arguments\":{\"title\":\"\\ud800\"}}}",
        r#"{"jsonrpc":"2.0","id":1e999,"method":"ping"}"#,
        r##"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"notify","arguments":{"title":{"$ref":"#"}}}}"##,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"ask_user","arguments":{"question":"Q","options":[[],{}]}}}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"set_widget","arguments":{"id":"w","widget":{"__proto__":{"x":1}}}}}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":{"x":1}}}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","clientInfo":{"name":["x"]}}}"#,
        deep.as_str(),
        wide.as_str(),
        long_method.as_str(),
    ];
    let mut server = ready();
    for line in nasty {
        match server.handle_line(line) {
            Step::Reply(reply) => {
                assert!(json::parse(&reply).is_ok(), "{line:.60}");
                assert!(reply.len() < 2_000, "{line:.60}");
            }
            Step::Silent | Step::Call(_) | Step::Cancelled(_) => {}
        }
    }
    // Every way to cut a good message short.
    for cut in 0..ASK.len() {
        if !ASK.is_char_boundary(cut) {
            continue;
        }
        let Step::Reply(reply) = server.handle_line(&ASK[..cut]) else {
            panic!("a cut message was accepted at {cut}");
        };
        assert!(reply.contains("\"error\""));
    }
}

#[test]
fn a_message_that_is_too_long_is_answered_as_unreadable() {
    let line = Server::too_long();
    let reply = json::parse(&line).unwrap();
    assert!(reply.get("id").is_some_and(Value::is_null));
    assert_eq!(
        reply.lookup("error.code").and_then(Value::as_i64),
        Some(rpc::PARSE_ERROR)
    );
}
