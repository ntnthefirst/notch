//! Tuning of the system page.

/// At or below this level a battery that is draining shows as low. It is
/// where Windows turns battery saver on by default.
pub const BATTERY_LOW_PERCENT: u8 = 20;
/// At or below this level a battery that is draining shows as critical.
pub const BATTERY_CRITICAL_PERCENT: u8 = 10;
