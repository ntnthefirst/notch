//! Limits and timing of call detection.

/// Most records of device use that are read per device and per kind of
/// app.
pub const USAGE_RECORDS_MAX: usize = 512;

/// Windows writes the start or the end of device use as several values.
/// After the first one changed, the rest gets this long to land before
/// the records are read.
pub const USAGE_SETTLE_MS: u32 = 50;
