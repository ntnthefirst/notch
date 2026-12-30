//! The icon in the notification area: how long the app keeps trying to
//! get it there. Its picture and colours are those of the logo, in
//! [`super::brand`].

/// How long to wait before trying again when the notification area did
/// not take the icon, and how often. At sign-in the app can be earlier
/// than the taskbar, or the shell too busy to answer.
pub const RETRY_MS: u32 = 2_000;
pub const RETRIES: u32 = 10;
