//! `notch.exe --hook <event>`: an AI tool reports where a session stands.
//!
//! The tool starts this process at moments in its own work and may wait
//! for it. So a hook never prints, never fails, and is gone within a few
//! tens of milliseconds whatever happens: without a panel it stops before
//! it has read a byte.

mod scan;

use std::io::Read;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::hub::{Change, SessionReport, State};
use super::{Tool, text};
use crate::ipc::{self, Request};
use crate::platform::pipe;
use crate::profile::Profile;
use crate::theme::ai as limits;

/// The moments an AI tool can report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookEvent {
    SessionStart,
    PromptSubmit,
    PreToolUse,
    PostToolUse,
    Notification,
    Stop,
    SessionEnd,
    /// Codex ran its `notify` program.
    CodexNotify,
}

impl HookEvent {
    pub const ALL: [Self; 8] = [
        Self::SessionStart,
        Self::PromptSubmit,
        Self::PreToolUse,
        Self::PostToolUse,
        Self::Notification,
        Self::Stop,
        Self::SessionEnd,
        Self::CodexNotify,
    ];

    /// The word after `--hook` on the command line.
    pub const fn code(self) -> &'static str {
        match self {
            Self::SessionStart => "session-start",
            Self::PromptSubmit => "prompt-submit",
            Self::PreToolUse => "pre-tool-use",
            Self::PostToolUse => "post-tool-use",
            Self::Notification => "notification",
            Self::Stop => "stop",
            Self::SessionEnd => "session-end",
            Self::CodexNotify => "codex-notify",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|event| event.code() == code)
    }

    pub const fn tool(self) -> Tool {
        match self {
            Self::CodexNotify => Tool::Codex,
            _ => Tool::ClaudeCode,
        }
    }

    /// Whether the payload comes as an argument instead of on stdin.
    pub const fn payload_is_argument(self) -> bool {
        matches!(self, Self::CodexNotify)
    }
}

const FIELDS: &[&str] = &[
    "session_id",
    "cwd",
    "prompt",
    "notification_type",
    "message",
    "last_assistant_message",
    "type",
    "thread-id",
    "last-assistant-message",
];

/// What to tell the panel about a hook payload. Nothing when the payload
/// names no session or reports something the AI page does not show.
pub fn report(event: HookEvent, payload: &str) -> Option<SessionReport> {
    let fields = scan::strings(payload, FIELDS, limits::HOOK_FIELD_MAX_CHARS);
    let session_key = match event.tool() {
        Tool::Codex => "thread-id",
        _ => "session_id",
    };
    let session = fields.whole(session_key).and_then(text::id)?;
    let (change, message) = match event {
        HookEvent::SessionStart => (Change::Opened, None),
        HookEvent::PromptSubmit => (Change::Prompt, fields.get("prompt")),
        HookEvent::PreToolUse | HookEvent::PostToolUse => (Change::State(State::Working), None),
        HookEvent::Notification => match fields.whole("notification_type") {
            Some("idle_prompt") => (Change::Idle, None),
            // Without a type it is a notification from before there were
            // types, and those all asked for the user.
            Some(
                "permission_prompt"
                | "elicitation_dialog"
                | "elicitation_url_dialog"
                | "agent_needs_input",
            )
            | None => (Change::State(State::Waiting), fields.get("message")),
            Some(_) => return None,
        },
        HookEvent::Stop => (
            Change::State(State::Done),
            fields.get("last_assistant_message"),
        ),
        HookEvent::SessionEnd => (Change::Ended, None),
        HookEvent::CodexNotify => match fields.whole("type") {
            Some("agent-turn-complete") => (
                Change::State(State::Done),
                fields.get("last-assistant-message"),
            ),
            _ => return None,
        },
    };
    Some(SessionReport {
        tool: Some(event.tool()),
        session: session.to_owned(),
        cwd: fields.whole("cwd").unwrap_or("").to_owned(),
        change,
        message: message.map(str::to_owned),
    })
}

/// Runs a hook for the real process: the payload from `argument` or from
/// stdin, the panel of `profile`.
pub fn run(profile: &Profile, event: HookEvent, argument: Option<String>) {
    let payload = match argument {
        Some(argument) if event.payload_is_argument() => Payload::Given(argument),
        _ => Payload::from_reader(|| Box::new(std::io::stdin())),
    };
    deliver(
        &ipc::endpoint(profile),
        event,
        payload,
        Duration::from_millis(limits::HOOK_BUDGET_MS),
    );
}

enum Payload {
    Given(String),
    /// Opens the stream to read the payload from.
    Read(Box<dyn FnOnce() -> Box<dyn Read> + Send>),
}

/// Tells the panel at `endpoint`, within `budget`. Every failure is
/// silent: the AI tool must not notice whether a panel is there.
fn deliver(endpoint: &str, event: HookEvent, payload: Payload, budget: Duration) {
    let deadline = Instant::now() + budget;
    if !pipe::exists(endpoint) {
        return;
    }
    let reserve = Duration::from_millis(limits::HOOK_SEND_MS).min(budget / 2);
    let Some(payload) = payload.text(deadline.checked_sub(reserve).unwrap_or(deadline)) else {
        return;
    };
    let Some(report) = report(event, &payload) else {
        return;
    };
    if let Ok(link) = ipc::client::open(endpoint, deadline) {
        // A hook does not wait for an answer; there is none.
        let _ = link.send(&Request::Session(report), deadline);
    }
}

impl Payload {
    fn from_reader(open: impl FnOnce() -> Box<dyn Read> + Send + 'static) -> Self {
        Self::Read(Box::new(open))
    }

    /// The payload as text, cut to its size limit. Nothing when it has not
    /// arrived by `deadline`.
    fn text(self, deadline: Instant) -> Option<String> {
        let bytes = match self {
            Self::Given(text) => text.into_bytes(),
            Self::Read(open) => {
                // Reading cannot be given a time limit, so another thread
                // does it. When it is too slow it is left behind; the
                // process ends without it.
                let (sender, received) = mpsc::channel();
                thread::Builder::new()
                    .name("notch-hook-stdin".to_owned())
                    .spawn(move || {
                        let mut bytes = Vec::new();
                        let limit = limits::HOOK_PAYLOAD_MAX_BYTES as u64;
                        let _ = open().take(limit).read_to_end(&mut bytes);
                        let _ = sender.send(bytes);
                    })
                    .ok()?;
                let left = deadline.saturating_duration_since(Instant::now());
                received.recv_timeout(left).ok()?
            }
        };
        let cut = bytes.len().min(limits::HOOK_PAYLOAD_MAX_BYTES);
        // A cut can fall inside a character; what is whole still counts.
        Some(String::from_utf8_lossy(&bytes[..cut]).into_owned())
    }
}

#[cfg(test)]
mod tests;
