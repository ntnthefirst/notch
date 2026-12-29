//! JSON-RPC 2.0 the way MCP uses it over stdio: one message per line.
//!
//! Reading sorts a line into a request, a notification or something to
//! turn down, and never fails on what is in it.

use crate::json::{self, Limits, Object, Value};
use crate::theme::ai as limits;

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
/// MCP's code for a request that comes before `initialize`.
pub const NOT_INITIALIZED: i64 = -32002;

/// The id of a request: a string or a number, sent back as it came.
#[derive(Clone, Debug, PartialEq)]
pub struct Id(Value);

impl Id {
    pub(super) fn from_json(value: &Value) -> Option<Self> {
        matches!(value, Value::String(_) | Value::Number(_)).then(|| Self(value.clone()))
    }
}

/// One line from the client, sorted.
#[derive(Clone, Debug, PartialEq)]
pub enum Incoming {
    Request {
        id: Id,
        method: String,
        params: Object,
    },
    Notification {
        method: String,
        params: Object,
    },
    /// Nothing to do and nothing to say: an answer to a request this
    /// server never made, or a notification that makes no sense.
    Ignored,
    /// Not a message this server takes. The error goes back under `id`,
    /// or under `null` when the id could not be read.
    Invalid {
        id: Option<Id>,
        code: i64,
        message: &'static str,
    },
}

const fn invalid(id: Option<Id>, code: i64, message: &'static str) -> Incoming {
    Incoming::Invalid { id, code, message }
}

/// Sorts one line.
pub fn read(line: &str) -> Incoming {
    let limits = Limits {
        max_bytes: limits::MCP_LINE_MAX_BYTES,
        max_depth: limits::MCP_DEPTH_MAX,
    };
    let message = match json::parse_with(line, limits) {
        Ok(Value::Object(message)) => message,
        Ok(Value::Array(_)) => {
            return invalid(None, INVALID_REQUEST, "Batches are not supported.");
        }
        Ok(_) => return invalid(None, INVALID_REQUEST, "A message must be an object."),
        Err(_) => return invalid(None, PARSE_ERROR, "The message is not valid JSON."),
    };
    let id = match message.get("id") {
        None => None,
        Some(value) => match Id::from_json(value) {
            Some(id) => Some(id),
            None => {
                return invalid(None, INVALID_REQUEST, "An id is a string or a number.");
            }
        },
    };
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return invalid(id, INVALID_REQUEST, "\"jsonrpc\" must be \"2.0\".");
    }
    let method = match message.get("method") {
        Some(Value::String(method)) => method.clone(),
        Some(_) => return invalid(id, INVALID_REQUEST, "A method is a string."),
        None if message.contains_key("result") || message.contains_key("error") => {
            return Incoming::Ignored;
        }
        None => return invalid(id, INVALID_REQUEST, "The message has no method."),
    };
    let params = match message.get("params") {
        None => Some(Object::new()),
        Some(Value::Object(params)) => Some(params.clone()),
        Some(_) => None,
    };
    match (id, params) {
        (Some(id), Some(params)) => Incoming::Request { id, method, params },
        (Some(id), None) => invalid(Some(id), INVALID_PARAMS, "Params must be an object."),
        (None, Some(params)) => Incoming::Notification { method, params },
        (None, None) => Incoming::Ignored,
    }
}

/// The line that answers request `id` with `result`.
pub fn result(id: &Id, result: Value) -> String {
    let mut message = envelope(Some(id));
    message.insert("result", result);
    json::to_compact(&Value::Object(message))
}

/// The line that turns a message down.
pub fn error(id: Option<&Id>, code: i64, message: &str) -> String {
    let mut error = Object::new();
    error.insert("code", code);
    error.insert("message", message);
    let mut envelope = envelope(id);
    envelope.insert("error", error);
    json::to_compact(&Value::Object(envelope))
}

fn envelope(id: Option<&Id>) -> Object {
    let mut message = Object::new();
    message.insert("jsonrpc", "2.0");
    message.insert("id", id.map_or(Value::Null, |id| id.0.clone()));
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code_of(line: &str) -> Option<(Option<Id>, i64)> {
        match read(line) {
            Incoming::Invalid { id, code, .. } => Some((id, code)),
            _ => None,
        }
    }

    fn id(text: &str) -> Id {
        Id(json::parse(text).unwrap())
    }

    #[test]
    fn a_request_has_an_id_and_a_notification_has_none() {
        let request = read(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
        assert_eq!(
            request,
            Incoming::Request {
                id: id("1"),
                method: "ping".to_owned(),
                params: Object::new()
            }
        );
        let note = read(r#"{"jsonrpc":"2.0","method":"notifications/initialized","params":{}}"#);
        assert!(matches!(note, Incoming::Notification { method, .. }
            if method == "notifications/initialized"));
    }

    #[test]
    fn ids_come_back_exactly_as_they_were_sent() {
        for sent in [
            "7",
            "\"abc\"",
            "-3",
            "12345678901234567890123",
            "\"\"",
            "1.5",
        ] {
            let line = format!(r#"{{"jsonrpc":"2.0","id":{sent},"method":"ping"}}"#);
            let Incoming::Request { id, .. } = read(&line) else {
                panic!("{line}");
            };
            let answer = result(&id, Value::Object(Object::new()));
            assert_eq!(
                answer,
                format!(r#"{{"jsonrpc":"2.0","id":{sent},"result":{{}}}}"#)
            );
        }
    }

    #[test]
    fn what_is_not_json_is_a_parse_error_without_an_id() {
        let deep = "[".repeat(10_000);
        for line in ["", "{", "nonsense", "{\"id\":1,}", "\u{0}", deep.as_str()] {
            assert_eq!(code_of(line), Some((None, PARSE_ERROR)), "{line:.20}");
        }
    }

    #[test]
    fn what_is_json_but_not_a_message_is_an_invalid_request() {
        for line in [
            "[]",
            r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#,
            "null",
            "7",
            "\"ping\"",
            "{}",
            r#"{"jsonrpc":"2.0"}"#,
            r#"{"jsonrpc":"1.0","method":"ping"}"#,
            r#"{"jsonrpc":2.0,"method":"ping"}"#,
            r#"{"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":[1],"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":{},"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":true,"method":"ping"}"#,
        ] {
            assert_eq!(code_of(line), Some((None, INVALID_REQUEST)), "{line}");
        }
    }

    #[test]
    fn an_error_names_the_request_when_its_id_could_be_read() {
        assert_eq!(
            code_of(r#"{"jsonrpc":"2.0","id":5,"method":7}"#),
            Some((Some(id("5")), INVALID_REQUEST))
        );
        assert_eq!(
            code_of(r#"{"jsonrpc":"2.0","id":"a"}"#),
            Some((Some(id("\"a\"")), INVALID_REQUEST))
        );
        assert_eq!(
            code_of(r#"{"id":5,"method":"ping"}"#),
            Some((Some(id("5")), INVALID_REQUEST))
        );
        for params in ["[1,2]", "\"x\"", "3", "null", "true"] {
            let line = format!(r#"{{"jsonrpc":"2.0","id":5,"method":"ping","params":{params}}}"#);
            assert_eq!(
                code_of(&line),
                Some((Some(id("5")), INVALID_PARAMS)),
                "{line}"
            );
        }
    }

    #[test]
    fn answers_and_senseless_notifications_are_ignored() {
        for line in [
            r#"{"jsonrpc":"2.0","id":1,"result":{}}"#,
            r#"{"jsonrpc":"2.0","id":1,"error":{"code":1,"message":"x"}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/x","params":[1]}"#,
        ] {
            assert_eq!(read(line), Incoming::Ignored, "{line}");
        }
    }

    #[test]
    fn a_key_given_twice_is_not_accepted() {
        let line = r#"{"jsonrpc":"2.0","id":1,"method":"ping","method":"tools/call"}"#;
        assert_eq!(code_of(line), Some((None, PARSE_ERROR)));
    }

    #[test]
    fn replies_are_one_line_whatever_is_in_them() {
        let text = Value::from("line one\nline two\r\ntab\t\"quote\"");
        let answer = result(&id("1"), text);
        assert!(!answer.contains('\n') && !answer.contains('\r'), "{answer}");
        let refusal = error(None, PARSE_ERROR, "bad\nline");
        assert!(!refusal.contains('\n'));
        assert_eq!(
            error(Some(&id("\"q\"")), METHOD_NOT_FOUND, "No such method."),
            r#"{"jsonrpc":"2.0","id":"q","error":{"code":-32601,"message":"No such method."}}"#
        );
        assert!(refusal.starts_with(r#"{"jsonrpc":"2.0","id":null,"error":"#));
    }

    #[test]
    fn a_line_over_the_limit_is_not_parsed() {
        let padding = "x".repeat(limits::MCP_LINE_MAX_BYTES);
        let line = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"ping","pad":"{padding}"}}"#);
        assert_eq!(code_of(&line), Some((None, PARSE_ERROR)));
    }
}
