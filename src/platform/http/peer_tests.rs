//! Where an answer may come from. Like the other tests of the fetcher,
//! these talk to a listener on 127.0.0.1 over plain HTTP; where a proxy is
//! named, it is that same listener. Nothing leaves this computer.

use super::tests::{Ask, answer, get_from, serve};
use super::*;

#[test]
fn an_answer_from_this_computer_is_dropped_under_the_rule_outside_tests() {
    // What a name that changed its answer after the first look comes down
    // to: the connection is to this computer, and only the rule differs
    // from the other tests.
    for host in ["127.0.0.1", "localhost"] {
        let (port, requests) = serve(vec![answer("200 OK", b"from inside")]);
        let target = |peers| Target {
            host,
            port,
            path: "/inside",
            secure: false,
            way: Way::Direct,
            peers,
        };
        let outcome = get_from(&target(Peers::Public), &Ask::default());
        assert_eq!(outcome, Err(FetchError::Local), "{host}");
        // The server did answer: it is the answer that was not taken.
        let request = requests.recv().unwrap();
        assert!(request.starts_with("GET /inside "), "{request}");

        let (port, _requests) = serve(vec![answer("200 OK", b"from inside")]);
        let target = Target {
            port,
            ..target(Peers::Loopback)
        };
        let response = get_from(&target, &Ask::default()).unwrap();
        assert_eq!(response.body, b"from inside", "{host}");
    }
}

#[test]
fn a_redirect_from_this_computer_is_not_handed_back_either() {
    let moved = "302 Found\r\nLocation: https://example.com/next";
    let (port, _requests) = serve(vec![answer(moved, b"")]);
    let target = Target {
        host: "127.0.0.1",
        port,
        path: "/old",
        secure: false,
        way: Way::Direct,
        peers: Peers::Public,
    };
    assert_eq!(get_from(&target, &Ask::default()), Err(FetchError::Local));
}

#[test]
fn through_a_proxy_the_address_of_the_proxy_is_not_held_against_the_server() {
    // The listener stands in for the user's proxy, once set by name and
    // once by address. The server it is asked for is an address nothing
    // can connect to: WinHTTP goes around a proxy for an address of this
    // computer, and a request that went around this one reaches nothing.
    for proxy in ["localhost", "127.0.0.1"] {
        let (port, requests) = serve(vec![answer("200 OK", b"from the proxy")]);
        let target = Target {
            host: "0.0.0.0",
            port,
            path: "/through",
            secure: false,
            way: Way::Through(format!("{proxy}:{port}")),
            peers: Peers::Public,
        };
        let response = get_from(&target, &Ask::default());
        assert_eq!(
            response.map(|response| response.body),
            Ok(b"from the proxy".to_vec()),
            "{proxy}"
        );
        let request = requests.recv().unwrap();
        assert!(
            request.starts_with(&format!("GET http://0.0.0.0:{port}/through ")),
            "{request}"
        );
    }
}
