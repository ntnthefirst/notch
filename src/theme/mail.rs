//! Limits, pauses and sizes of the mail page and the accounts behind it.

use std::time::Duration;

use super::TextStyle;
use super::clock::{MINUTE_MS, SECOND_MS};
use super::typography::BODY;

/// How many accounts there can be: each has a connection of its own.
pub const MAX_ACCOUNTS: usize = 5;
/// The longest address, server name and password that are taken.
pub const MAX_ADDRESS_CHARS: usize = 254;
pub const MAX_PASSWORD_BYTES: usize = 256;
/// The longest sealed password that is read from disk, in bytes.
pub const MAX_SEALED_BYTES: usize = 4 * 1024;

/// How many messages of an inbox are listed, from the newest on.
pub const LISTED: u32 = 50;
/// How much of a message is fetched. Its text stands at the start; what
/// is large is nearly always a file behind it.
pub const BODY_BYTES: usize = 192 * 1024;
/// The largest answer of a server: one message and the words around it.
pub const MAX_REPLY_BYTES: usize = BODY_BYTES + 64 * 1024;
/// How deep the lists of an answer may be nested.
pub const MAX_REPLY_DEPTH: usize = 16;
/// How many requests may wait for the server at a time.
pub const MAX_WAITING: usize = 16;

/// The longest name and subject that are kept of a message.
pub const MAX_HEADER_CHARS: usize = 300;
/// How deep a message may hold parts in parts, and how many are looked at.
pub const MAX_PARTS_DEPTH: usize = 8;
pub const MAX_PARTS: usize = 64;
/// How much text of a message is shown, in how many paragraphs, and how
/// many of its links and names of files.
pub const MAX_TEXT_CHARS: usize = 40_000;
pub const MAX_PIECES: usize = 400;
pub const MAX_LINKS: usize = 80;
/// A paragraph longer than this, in bytes, goes on in the next one, so
/// that only what is in view has to be laid out.
pub const LONG_PIECE: usize = 1_500;
pub const MAX_FILES: usize = 8;
/// The longest words of a link.
pub const MAX_LINK_CHARS: usize = 120;
/// How many elements of HTML are left out by looking for their end.
pub const MAX_SKIPS: usize = 64;
/// A line of plain text at least this long was broken by the program that
/// wrote it, and goes on in the next one.
pub const WRAPPED_CHARS: usize = 60;

/// How many messages that were read stay in memory while the page shows.
pub const KEPT_BODIES: usize = 8;

/// How long a server may take to answer, in milliseconds.
pub const ANSWER_MS: u64 = 30 * SECOND_MS;
/// A server may hang up on a client that has waited for mail for half an
/// hour, so the waiting starts anew before that.
pub const RENEW_MS: u64 = 25 * MINUTE_MS;
/// How often is looked with a server that cannot say when mail comes.
pub const POLL_MS: u64 = 5 * MINUTE_MS;
/// How long a connection stays when the page goes: whoever opens the panel
/// again a moment later does not wait for a new one.
pub const LINGER_MS: u64 = MINUTE_MS;
/// The pauses before the next attempt after one that failed. The last one
/// holds from then on.
pub const RETRY_MS: [u64; 5] = [
    5 * SECOND_MS,
    30 * SECOND_MS,
    2 * MINUTE_MS,
    10 * MINUTE_MS,
    30 * MINUTE_MS,
];
/// Where mail servers listen for encrypted connections.
pub const PORT: u16 = 993;
/// How long connecting and sending may take.
pub const CONNECT_WAIT: Duration = Duration::from_secs(20);
/// How much is read from a connection in one go.
pub const READ_BYTES: u32 = 16 * 1024;

// The page, in DIPs.

/// Width of the zone with the messages, on the left.
pub const LIST_WIDTH: f32 = 264.0;
/// Height of a message in that list; larger text makes it higher.
pub const MAIL_ROW: f32 = 44.0;
/// The air above and below the two lines of a row of larger text.
pub const MAIL_ROW_PAD: f32 = 8.0;
/// The dot of a message that was not read, and the room it stands in.
pub const UNREAD_DOT: f32 = 8.0;
/// What a message is read in.
pub const MAIL_TEXT: TextStyle = TextStyle { line: 20.0, ..BODY };
/// The most lines the subject of an open message takes.
pub const SUBJECT_LINES: u32 = 2;
/// The most lines one paragraph takes: as many as it can have letters.
pub const PIECE_LINES: u32 = LONG_PIECE as u32 + 1;

const _: () = assert!(RENEW_MS < 29 * MINUTE_MS);
