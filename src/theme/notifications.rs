//! Limits of the notifications page.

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
