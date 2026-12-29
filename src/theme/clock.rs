//! Units of the millisecond clock that the pure models run on.
//!
//! Those models never read a clock themselves. The caller passes the time
//! in, as milliseconds, so every rule can be tested on a made-up timeline.

pub const SECOND_MS: u64 = 1_000;
pub const MINUTE_MS: u64 = 60 * SECOND_MS;
pub const HOUR_MS: u64 = 60 * MINUTE_MS;
pub const DAY_MS: u64 = 24 * HOUR_MS;
