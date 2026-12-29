//! Phone sharing: the look of the page a phone opens, and the limits that
//! keep a sharing session small and short.

use std::time::Duration;

use super::Color;

// The phone page is dark, like the notch itself.
pub const PAGE_BACKGROUND: Color = Color::rgb(10, 10, 12);
pub const PAGE_SURFACE: Color = Color::rgb(24, 24, 28);
pub const PAGE_BORDER: Color = Color::rgb(44, 44, 50);
pub const PAGE_TEXT: Color = Color::rgb(242, 242, 245);
pub const PAGE_MUTED: Color = Color::rgb(154, 154, 164);
pub const PAGE_ACCENT: Color = Color::rgb(122, 167, 255);
pub const PAGE_WARNING: Color = Color::rgb(255, 207, 107);
pub const PAGE_ERROR: Color = Color::rgb(255, 138, 128);
pub const PAGE_DONE: Color = Color::rgb(125, 220, 154);

/// Corner radius of cards and buttons on the page, in CSS pixels.
pub const PAGE_RADIUS: u32 = 14;
/// Widest the page content gets on a large screen, in CSS pixels.
pub const PAGE_MAX_WIDTH: u32 = 560;
/// How often the page asks whether the list of files changed.
pub const PAGE_REFRESH: Duration = Duration::from_secs(5);

/// Phones open a handful of connections at once; more than this is not a
/// phone looking at one page.
pub const MAX_CONNECTIONS: usize = 8;
/// A request head has to arrive in full within this time.
pub const HEAD_TIMEOUT: Duration = Duration::from_secs(10);
/// A transfer that moves less than one chunk in this time is given up,
/// and so is an answer that is not taken in this time.
pub const STALL_TIMEOUT: Duration = Duration::from_secs(20);
/// Sharing stops by itself after this long without a visit or transfer.
pub const IDLE_STOP: Duration = Duration::from_secs(10 * 60);
/// Largest single file a phone may send.
pub const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// Most a phone may send during one session, all files together.
pub const MAX_TOTAL_BYTES: u64 = 16 * 1024 * 1024 * 1024;

/// Largest request head, and the longest single line in it. The request
/// line carries a percent-encoded file name, so a line can be long.
pub const MAX_HEAD_BYTES: usize = 8 * 1024;
pub const MAX_LINE_BYTES: usize = 4 * 1024;
pub const MAX_HEADERS: usize = 48;

/// Longest wait on a socket before looking whether the session stopped or
/// the connection's time is up. Also how fast a stop takes effect.
pub const WAIT_SLICE: Duration = Duration::from_millis(50);
/// Bytes moved between socket and disk in one step.
pub const CHUNK_BYTES: usize = 64 * 1024;
/// After an answer, how long and how much of an unread request is still
/// taken in, so the answer is not lost to a connection reset.
pub const LINGER: Duration = Duration::from_millis(500);
pub const LINGER_BYTES: usize = 256 * 1024;

/// Longest file name a received file gets, in UTF-16 units. Well below the
/// Windows limit, to leave room for the folder and a numbered copy.
pub const MAX_NAME_UNITS: usize = 120;
/// Longest extension that is kept when a name has to be shortened.
pub const MAX_EXTENSION_UNITS: usize = 16;
/// Highest number tried for a copy, as in `photo (2).jpg`.
pub const MAX_COPIES: u32 = 9_999;
