//! Tuning of focus sessions and the countdown timer.

use super::clock::{HOUR_MS, MINUTE_MS, SECOND_MS};

/// Shortest and longest focus session. Any other length is brought inside.
pub const SESSION_MIN_MS: u64 = MINUTE_MS;
pub const SESSION_MAX_MS: u64 = 8 * HOUR_MS;

/// Shortest and longest countdown.
pub const COUNTDOWN_MIN_MS: u64 = SECOND_MS;
pub const COUNTDOWN_MAX_MS: u64 = 24 * HOUR_MS;

/// A distracting app may stay in front this long before the nudge.
pub const NUDGE_AFTER_MS: u64 = MINUTE_MS;
/// The same app is not nudged about again within this time.
pub const NUDGE_INTERVAL_MS: u64 = 10 * MINUTE_MS;
/// Apps that count as distracting until the user picks their own.
pub const DISTRACTING_APPS: &[&str] =
    &["discord", "steam", "steamwebhelper", "telegram", "whatsapp"];

/// Most held notifications that are handed back after a session. Beyond
/// this the oldest are let go; they are still counted.
pub const HELD_MAX: usize = 500;
