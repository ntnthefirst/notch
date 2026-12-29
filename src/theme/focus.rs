//! Tuning of the countdown timer.

use super::clock::{HOUR_MS, SECOND_MS};

/// Shortest and longest countdown.
pub const COUNTDOWN_MIN_MS: u64 = SECOND_MS;
pub const COUNTDOWN_MAX_MS: u64 = 24 * HOUR_MS;
