//! Who gets in: what a request has to look like before its content is read.
//!
//! The order matters. Where a request comes from is looked at first, so a
//! web page that talks to this PC learns nothing, not even whether its key
//! was right.

use super::key::Key;
use crate::mcp::server::PROTOCOLS;
use crate::phone::http::{Head, Method, Status};

/// The one path that is served.
pub const PATH: &str = "/mcp";
pub(super) const SESSION_HEADER: &str = "mcp-session-id";
const VERSION_HEADER: &str = "mcp-protocol-version";

/// Lets a request in, or names the status to turn it away with.
pub(super) fn check(head: &Head, port: u16, key: &Key) -> Result<(), Status> {
    let host = head.header("host").unwrap_or_default();
    // A page of a website that points its own name at this PC still sends
    // that name here.
    if !is_this_pc(host, Some(port)) {
        return Err(Status::Forbidden);
    }
    if head.header("origin").is_some_and(|from| !is_local(from)) {
        return Err(Status::Forbidden);
    }
    if head.target != PATH {
        return Err(Status::NotFound);
    }
    if !head.header("authorization").is_some_and(|a| key.opens(a)) {
        return Err(Status::Unauthorized);
    }
    let version = head.header(VERSION_HEADER);
    if version.is_some_and(|version| !PROTOCOLS.contains(&version)) {
        return Err(Status::BadRequest);
    }
    match head.method {
        // There is no stream of its own for messages nobody asked for.
        Method::Get => Err(Status::MethodNotAllowed),
        Method::Post if !is_json(head) => Err(Status::BadRequest),
        Method::Post | Method::Delete => Ok(()),
    }
}

/// Whether the client can take its answer as a stream of events.
pub(super) fn takes_events(head: &Head) -> bool {
    head.header("accept")
        .is_some_and(|accept| accept.to_ascii_lowercase().contains("text/event-stream"))
}

fn is_json(head: &Head) -> bool {
    head.header("content-type").is_some_and(|kind| {
        let kind = kind.split(';').next().unwrap_or_default().trim();
        kind.eq_ignore_ascii_case("application/json")
    })
}

fn is_local(origin: &str) -> bool {
    origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .is_some_and(|host| is_this_pc(host, None))
}

/// Whether `host` is a name of this PC: with exactly this port, or with
/// any port or none.
fn is_this_pc(host: &str, port: Option<u16>) -> bool {
    let (name, given) = match host.rsplit_once(':') {
        Some((name, digits)) if !digits.ends_with(']') => (name, Some(digits)),
        _ => (host, None),
    };
    let known = ["127.0.0.1", "localhost", "[::1]"];
    let right_port = match port {
        Some(port) => given == Some(port.to_string().as_str()),
        None => given.is_none_or(|digits| digits.parse::<u16>().is_ok()),
    };
    right_port && known.iter().any(|own| name.eq_ignore_ascii_case(own))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phone::http::{Limits, Parsed, parse_head};

    const PORT: u16 = 47_600;

    fn key() -> Key {
        Key::from_text(&"ab".repeat(32)).unwrap()
    }

    fn head(line: &str, headers: &[&str]) -> Head {
        let text = format!("{line} HTTP/1.1\r\n{}\r\n\r\n", headers.join("\r\n"));
        match parse_head(text.as_bytes(), &Limits::default()).unwrap() {
            Parsed::Complete { head, .. } => head,
            Parsed::Partial => panic!("the head is complete"),
        }
    }

    /// A request that is let in, with `extra` headers.
    fn with(host: &str, extra: &[&str]) -> Result<(), Status> {
        let (host, bearer) = (
            format!("Host: {host}"),
            format!("Authorization: {}", key().bearer()),
        );
        let mut headers = vec![
            host.as_str(),
            bearer.as_str(),
            "Content-Length: 0",
            "Content-Type: application/json; charset=utf-8",
        ];
        headers.extend(extra);
        check(&head("POST /mcp", &headers), PORT, &key())
    }

    #[test]
    fn only_a_name_of_this_pc_with_the_right_port_is_the_host() {
        for good in ["127.0.0.1:47600", "localhost:47600", "LocalHost:47600"] {
            assert_eq!(with(good, &[]), Ok(()), "{good}");
        }
        for bad in [
            "127.0.0.1",
            "localhost",
            "127.0.0.1:47601",
            "127.0.0.2:47600",
            "evil.example:47600",
            "localhost.evil.example:47600",
            "127.0.0.1:47600:47600",
            "127.0.0.1:047600",
            "",
        ] {
            assert_eq!(with(bad, &[]), Err(Status::Forbidden), "{bad}");
        }
    }

    #[test]
    fn a_web_page_from_elsewhere_is_turned_away() {
        for good in [
            "http://localhost",
            "http://localhost:3000",
            "https://127.0.0.1:8443",
            "http://[::1]:5173",
            "http://[::1]",
        ] {
            let origin = format!("Origin: {good}");
            assert_eq!(with("localhost:47600", &[&origin]), Ok(()), "{good}");
        }
        for bad in [
            "https://evil.example",
            "http://localhost.evil.example",
            "http://localhost:x",
            "http://127.0.0.1@evil.example",
            "null",
            "file://",
            "",
        ] {
            let origin = format!("Origin: {bad}");
            let outcome = with("localhost:47600", &[&origin]);
            assert_eq!(outcome, Err(Status::Forbidden), "{bad}");
        }
    }

    #[test]
    fn without_the_key_nothing_is_said() {
        let host = "Host: 127.0.0.1:47600";
        for line in ["GET /mcp", "DELETE /mcp"] {
            let outcome = check(&head(line, &[host]), PORT, &key());
            assert_eq!(outcome, Err(Status::Unauthorized));
        }
        let wrong = format!("Authorization: Bearer {}", "cd".repeat(32));
        let outcome = check(&head("GET /mcp", &[host, &wrong]), PORT, &key());
        assert_eq!(outcome, Err(Status::Unauthorized));
        // Somewhere else there is nothing at all, whoever asks.
        for target in [
            "GET /",
            "GET /mcp/",
            "GET /.well-known/oauth-protected-resource",
        ] {
            let outcome = check(&head(target, &[host]), PORT, &key());
            assert_eq!(outcome, Err(Status::NotFound));
        }
    }

    #[test]
    fn methods_versions_and_content_are_checked_with_the_key() {
        let host = "Host: 127.0.0.1:47600";
        let bearer = format!("Authorization: {}", key().bearer());
        let ask = |line: &str| check(&head(line, &[host, &bearer]), PORT, &key());
        assert_eq!(ask("GET /mcp"), Err(Status::MethodNotAllowed));
        assert_eq!(ask("DELETE /mcp"), Ok(()));
        let plain = [host, &bearer, "Content-Length: 0"];
        let outcome = check(&head("POST /mcp", &plain), PORT, &key());
        assert_eq!(outcome, Err(Status::BadRequest));

        for known in PROTOCOLS {
            let version = format!("MCP-Protocol-Version: {known}");
            assert_eq!(with("localhost:47600", &[&version]), Ok(()));
        }
        let newer = "MCP-Protocol-Version: 2026-07-28";
        let outcome = with("localhost:47600", &[newer]);
        assert_eq!(outcome, Err(Status::BadRequest));
    }

    #[test]
    fn a_stream_is_only_for_who_takes_one() {
        let host = "Host: 127.0.0.1:47600";
        let accept = |value: &str| head("GET /mcp", &[host, &format!("Accept: {value}")]);
        assert!(takes_events(&accept("application/json, Text/Event-Stream")));
        assert!(!takes_events(&accept("application/json")));
        assert!(!takes_events(&head("GET /mcp", &[host])));
    }
}
