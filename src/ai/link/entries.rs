//! The lines that a link adds to a tool's settings.

use super::{Address, toml};
use crate::ai::hook::HookEvent;
use crate::json::patch::Addition;
use crate::json::{Object, Value};
use crate::theme::ai as limits;

/// The name Notch has in the settings of a tool.
pub(super) const SERVER: &str = "notch";
const SERVERS_JSON: &str = "mcpServers";
pub(super) const SERVERS_TOML: &str = "mcp_servers";
pub(super) const NOTIFY_TOML: &str = "notify";

/// The entry for a JSON settings file that points at the running app.
pub(super) fn address_entry(to: &Address<'_>) -> Addition {
    let mut headers = Object::new();
    headers.insert("Authorization", to.key.bearer());
    let mut server = Object::new();
    server.insert("type", "http");
    server.insert("url", to.url);
    server.insert("headers", headers);
    // The default is too short for a question to the user.
    server.insert("timeout", limits::CLAUDE_TOOL_TIMEOUT_MS);
    Addition::key(&[SERVERS_JSON], SERVER, server)
}

/// The entry for a JSON settings file that starts a helper program.
pub(super) fn server_entry(exe: &str, typed: bool) -> Addition {
    let mut server = Object::new();
    if typed {
        server.insert("type", "stdio");
    }
    server.insert("command", exe);
    server.insert("args", vec![Value::from("--mcp")]);
    Addition::key(&[SERVERS_JSON], SERVER, server)
}

/// The hook events of Claude Code that say where a session stands.
const HOOKS: [(&str, HookEvent); 7] = [
    ("SessionStart", HookEvent::SessionStart),
    ("UserPromptSubmit", HookEvent::PromptSubmit),
    ("PreToolUse", HookEvent::PreToolUse),
    ("PostToolUse", HookEvent::PostToolUse),
    ("Notification", HookEvent::Notification),
    ("Stop", HookEvent::Stop),
    ("SessionEnd", HookEvent::SessionEnd),
];

pub(super) fn hook_entries(exe: &str) -> Vec<Addition> {
    HOOKS
        .iter()
        .map(|(name, event)| {
            // With `args` the program is started directly, not through a
            // shell, so the path needs no quoting and no shell has to
            // start first.
            let mut handler = Object::new();
            handler.insert("type", "command");
            handler.insert("command", exe);
            handler.insert(
                "args",
                vec![Value::from("--hook"), Value::from(event.code())],
            );
            handler.insert("timeout", limits::HOOK_TIMEOUT_SECONDS);
            let mut group = Object::new();
            group.insert("hooks", vec![Value::Object(handler)]);
            Addition::item(&["hooks", name], group)
        })
        .collect()
}

const BLOCK_START: &str = "# Added by Notch. Unlinking in Notch removes these lines again.";
const BLOCK_END: &str = "# End of what Notch added.";

/// The table for Codex: the address when there is one, and otherwise the
/// helper program.
pub(super) fn server_block(exe: &str, address: Option<&Address<'_>>, newline: &str) -> String {
    let (first, second) = match address {
        Some(to) => {
            let bearer = toml::quoted(&to.key.bearer());
            (
                format!("url = {}", toml::quoted(to.url)),
                format!("http_headers = {{ \"Authorization\" = {bearer} }}"),
            )
        }
        None => (
            format!("command = {}", toml::quoted(exe)),
            "args = [\"--mcp\"]".to_owned(),
        ),
    };
    block(
        &[
            format!("[{SERVERS_TOML}.{SERVER}]"),
            first,
            second,
            // The default is too short for a question to the user.
            format!("tool_timeout_sec = {}", limits::CODEX_TOOL_TIMEOUT_SECONDS),
        ],
        newline,
    )
}

pub(super) fn notify_block(exe: &str, newline: &str) -> String {
    let event = HookEvent::CodexNotify.code();
    let line = format!(
        "{NOTIFY_TOML} = [{}, \"--hook\", \"{event}\"]",
        toml::quoted(exe)
    );
    block(&[line], newline)
}

fn block(lines: &[String], newline: &str) -> String {
    let mut block = format!("{BLOCK_START}{newline}");
    for line in lines {
        block.push_str(line);
        block.push_str(newline);
    }
    block.push_str(BLOCK_END);
    block.push_str(newline);
    block
}
