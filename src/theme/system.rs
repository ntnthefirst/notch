//! Tuning of the system page.

/// At or below this level a battery that is draining shows as low. It is
/// where Windows turns battery saver on by default.
pub const BATTERY_LOW_PERCENT: u8 = 20;
/// At or below this level a battery that is draining shows as critical.
pub const BATTERY_CRITICAL_PERCENT: u8 = 10;

/// Most apps the launcher lists for what was typed.
pub const LAUNCHER_RESULTS_MAX: usize = 8;
/// Longest app name that is kept, in bytes. Real ones are far shorter;
/// anything longer is not something to show on a line.
pub const LAUNCHER_NAME_MAX_BYTES: usize = 256;

/// Most selected files a quick action takes along.
pub const QUICK_FILES_MAX: usize = 500;
