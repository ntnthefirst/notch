//! Limits of the notifications page and the pace of reading from Windows.

use super::clock::{MINUTE_MS, SECOND_MS};

/// Most notifications kept in memory. Older ones stay with Windows.
pub const ITEMS_MAX: usize = 200;
/// Most notifications kept for one app, so a chatty app cannot push every
/// other app out.
pub const ITEMS_PER_APP_MAX: usize = 50;

/// Longest title and body that are kept, in characters.
pub const TITLE_MAX_CHARS: usize = 120;
pub const BODY_MAX_CHARS: usize = 400;
/// Longest app name and app id that are kept, in characters.
pub const APP_NAME_MAX_CHARS: usize = 64;
pub const APP_ID_MAX_CHARS: usize = 256;

/// Most apps that can be muted.
pub const MUTED_MAX: usize = 256;
/// Most dismissed notifications that are remembered while Windows still
/// lists them. Beyond this the oldest may show up again.
pub const DISMISSED_MAX: usize = 1_024;

/// How often Windows is asked for its notifications while it does not
/// report changes by itself and they are on screen: the panel is open or
/// a call is shown.
pub const POLL_MS: u64 = 3 * SECOND_MS;
/// How often it is asked while the panel is out of sight. Every look wakes
/// the processor for nothing most of the time, and nobody is waiting.
pub const POLL_HIDDEN_MS: u64 = 15 * SECOND_MS;
/// How often it is asked anyway while it does report changes, to notice
/// when it stops doing so.
pub const SAFETY_POLL_MS: u64 = MINUTE_MS;
/// After this many changes in a row that Windows did not report, its
/// reports are no longer relied on.
pub const EVENT_MISSES_MAX: u8 = 2;

// Out of sight the looks are further apart than on screen, and reports
// that work never bring them closer together.
const _: () = assert!(POLL_MS < POLL_HIDDEN_MS && POLL_HIDDEN_MS <= SAFETY_POLL_MS);

/// The notifications page, in DIPs: the apps on the left, what one of them
/// said on the right.
pub const APPS_WIDTH: f32 = 208.0;
/// The tile of an app before its name.
pub const APP_TILE: f32 = 20.0;
/// The share of its full length the sentence about access is broken at,
/// which gives two lines of about the same length.
pub const ASK_BALANCE: f32 = 0.7;
