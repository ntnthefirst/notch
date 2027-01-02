//! Limits and timing of the AI side: sessions, questions, events, the link
//! to the panel and the MCP server.
//!
//! Everything that arrives here was written by another program. The limits
//! keep it short enough to show and small enough to hold in memory.

use super::clock::{HOUR_MS, MINUTE_MS, SECOND_MS};

/// Longest last message kept for a session, in characters.
pub const MESSAGE_MAX_CHARS: usize = 240;
/// Longest project name shown.
pub const PROJECT_MAX_CHARS: usize = 60;
/// Longest id of a session or a client. Longer ones are not ours.
pub const ID_MAX_CHARS: usize = 96;
/// Longest folder a session reports to be working in.
pub const CWD_MAX_CHARS: usize = 520;

/// Most sessions kept. The one heard from longest ago makes room.
pub const SESSIONS_MAX: usize = 32;
/// A finished session leaves the overview after this long.
pub const SESSION_DONE_EXPIRY_MS: u64 = 30 * MINUTE_MS;
/// A working session that stays silent this long has most likely crashed.
pub const SESSION_WORKING_EXPIRY_MS: u64 = 2 * HOUR_MS;
/// A session that waits for the user is kept this long.
pub const SESSION_WAITING_EXPIRY_MS: u64 = 12 * HOUR_MS;
/// A session that was opened but never worked is forgotten after this long.
pub const SESSION_OPENED_EXPIRY_MS: u64 = 12 * HOUR_MS;

pub const QUESTION_MAX_CHARS: usize = 300;
pub const OPTION_MAX_CHARS: usize = 60;
pub const OPTIONS_MIN: usize = 2;
pub const OPTIONS_MAX: usize = 6;
/// Most questions open at the same time, over all tools.
pub const QUESTIONS_OPEN_MAX: usize = 8;
/// How many ended questions are remembered at most.
pub const QUESTIONS_ENDED_MAX: usize = 32;
pub const QUESTION_TIMEOUT_MIN_MS: u64 = 10 * SECOND_MS;
pub const QUESTION_TIMEOUT_DEFAULT_MS: u64 = 2 * MINUTE_MS;
pub const QUESTION_TIMEOUT_MAX_MS: u64 = 15 * MINUTE_MS;
/// A closed question is remembered this long, so the tool that asked can
/// still fetch how it ended.
pub const QUESTION_KEEP_MS: u64 = 5 * MINUTE_MS;

pub const NOTICE_TITLE_MAX_CHARS: usize = 80;
pub const NOTICE_BODY_MAX_CHARS: usize = 240;
/// Most notices kept. The oldest makes room.
pub const NOTICES_MAX: usize = 16;
pub const NOTICE_EXPIRY_MS: u64 = 10 * MINUTE_MS;

/// Longest name of a widget or of the action a widget button reports.
pub const NAME_MAX_CHARS: usize = 40;
/// Largest widget a tool may send, as compact JSON.
pub const WIDGET_MAX_BYTES: usize = 16 * 1024;
/// Most widget names in one answer.
pub const WIDGETS_LISTED_MAX: usize = 64;

/// Most events kept for `read_events`. The oldest makes room.
pub const EVENTS_MAX: usize = 256;
/// Most events handed out in one read.
pub const EVENTS_PER_READ_MAX: u32 = 50;
pub const EVENTS_PER_READ_DEFAULT: u32 = 20;
/// Most clients whose place in the event queue is remembered.
pub const CLIENTS_MAX: usize = 64;

/// Largest message between a helper process and the panel.
pub const FRAME_MAX_BYTES: usize = 64 * 1024;
/// How long the MCP server waits for the panel to take a connection.
pub const PANEL_CONNECT_MS: u64 = 400;
/// How long the MCP server waits for the panel to read or answer.
pub const PANEL_IO_MS: u64 = 1_500;
/// How long the panel waits for a client that connected to say something.
pub const SERVER_IO_MS: u64 = 300;
/// How long the panel's own thread may take to answer a request.
pub const SERVER_ANSWER_MS: u64 = 1_000;

/// Everything a hook does, from start to exit, fits in this.
pub const HOOK_BUDGET_MS: u64 = 40;
/// How much of a hook payload is read. What the hook needs stands in front.
pub const HOOK_PAYLOAD_MAX_BYTES: usize = 64 * 1024;
/// Seconds after which the AI tool may stop waiting for a hook.
pub const HOOK_TIMEOUT_SECONDS: u64 = 5;

/// Largest message the MCP server reads from its client.
pub const MCP_LINE_MAX_BYTES: usize = 256 * 1024;
/// Deepest nesting the MCP server accepts in a message.
pub const MCP_DEPTH_MAX: usize = 32;
/// How often the MCP server asks the panel whether a question was answered.
pub const ASK_POLL_MS: u64 = 400;
/// How long past its deadline the MCP server still waits for the panel to
/// close a question, before it reports no answer by itself.
pub const ASK_GRACE_MS: u64 = 3 * SECOND_MS;
/// How many polls in a row may go without a word from the panel before the
/// MCP server takes the question for lost.
pub const ASK_MISSES_MAX: u32 = 5;
/// How many lines from the client may wait to be dealt with before the
/// MCP server stops reading for a moment.
pub const MCP_LINES_QUEUED: usize = 16;
/// Longest text a hook takes from one field of its payload.
pub const HOOK_FIELD_MAX_CHARS: usize = 1_024;
/// The part of a hook's time budget that is kept for telling the panel.
pub const HOOK_SEND_MS: u64 = 10;

/// Largest settings file of another program that linking reads. A larger
/// one is left alone.
pub const LINK_FILE_MAX_BYTES: u64 = 8 * 1024 * 1024;
/// How many backups of one file may carry the same time in their name.
pub const LINK_BACKUPS_PER_SECOND: u32 = 50;
/// How long Claude Code waits for a tool of Notch: the longest question and
/// a little more.
pub const CLAUDE_TOOL_TIMEOUT_MS: u64 = QUESTION_TIMEOUT_MAX_MS + MINUTE_MS;
/// The same for Codex, in seconds.
pub const CODEX_TOOL_TIMEOUT_SECONDS: u64 = CLAUDE_TOOL_TIMEOUT_MS / SECOND_MS;
