//! Limits and timing of call detection.

use super::clock::MINUTE_MS;

/// Most records of device use that are read per device and per kind of
/// app.
pub const USAGE_RECORDS_MAX: usize = 512;
/// Most open windows that are looked at.
pub const WINDOWS_MAX: usize = 1_024;
/// Longest window title that is read, in UTF-16 units. Enough to find the
/// name of a meeting service in it.
pub const WINDOW_TITLE_MAX_UNITS: usize = 512;

/// Windows writes the start or the end of device use as several values.
/// After the first one changed, the rest gets this long to land before
/// the records are read.
pub const USAGE_SETTLE_MS: u32 = 50;

/// A record of device use that says "in use" since more than this long
/// before Windows started was left open by a crash. The margin allows for
/// a clock that was corrected in the meantime.
pub const RESTART_MARGIN_MS: u64 = 5 * MINUTE_MS;
