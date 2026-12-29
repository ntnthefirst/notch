//! Putting messages into JSON objects and getting them out again.

use super::VERSION;
use crate::ai::Tool;
use crate::ai::hub::Client;
use crate::json::{self, Limits, Object, Value};
use crate::theme::ai as limits;

const VERSION_KEY: &str = "v";
pub(super) const KIND: &str = "kind";

/// A new message of this kind.
pub(super) fn envelope(kind: &str) -> Object {
    let mut message = Object::new();
    message.insert(VERSION_KEY, VERSION);
    message.insert(KIND, kind);
    message
}

pub(super) fn bytes(message: Object) -> Vec<u8> {
    json::to_compact(&Value::Object(message)).into_bytes()
}

/// The object in a frame, when it is one of this version.
pub(super) fn open(bytes: &[u8]) -> Option<Object> {
    let limits = Limits {
        max_bytes: limits::FRAME_MAX_BYTES,
        max_depth: limits::MCP_DEPTH_MAX,
    };
    let text = std::str::from_utf8(bytes).ok()?;
    let Value::Object(message) = json::parse_with(text, limits).ok()? else {
        return None;
    };
    (whole(&message, VERSION_KEY)? == VERSION).then_some(message)
}

pub(super) fn text(message: &Object, key: &str) -> Option<String> {
    message.get(key)?.as_str().map(str::to_owned)
}

pub(super) fn whole(message: &Object, key: &str) -> Option<u64> {
    message.get(key)?.as_u64()
}

pub(super) fn texts(message: &Object, key: &str) -> Option<Vec<String>> {
    message
        .get(key)?
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect()
}

pub(super) fn list(items: &[String]) -> Vec<Value> {
    items
        .iter()
        .map(|item| Value::from(item.as_str()))
        .collect()
}

const TOOL: &str = "tool";
const ID: &str = "id";
const CWD: &str = "cwd";

/// Adds the tool, when there is one. A missing key means an unknown tool.
pub(super) fn put_tool(message: &mut Object, tool: Option<Tool>) {
    if let Some(tool) = tool {
        message.insert(TOOL, tool.code());
    }
}

/// The tool, or nothing at all when the key holds something unknown.
pub(super) fn tool(message: &Object) -> Option<Option<Tool>> {
    match message.get(TOOL) {
        None => Some(None),
        Some(code) => Tool::from_code(code.as_str()?).map(Some),
    }
}

pub(super) fn client_to_json(client: &Client) -> Value {
    let mut object = Object::new();
    object.insert(ID, client.id.as_str());
    put_tool(&mut object, client.tool);
    object.insert(CWD, client.cwd.as_str());
    Value::Object(object)
}

pub(super) fn client(message: &Object) -> Option<Client> {
    let object = message.get("client")?.as_object()?;
    Some(Client {
        id: text(object, ID)?,
        tool: tool(object)?,
        cwd: text(object, CWD)?,
    })
}
