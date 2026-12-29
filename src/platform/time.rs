//! Times as Windows counts them: in steps of 100 nanoseconds since the
//! start of the year 1601.

/// Steps between the start of 1601 and the start of 1970.
const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;
const TICKS_PER_MS: u64 = 10_000;

/// A Windows time in Unix milliseconds. Zero, which Windows uses for "no
/// time", and anything else before 1970 become zero.
pub const fn filetime_to_unix_ms(ticks: u64) -> u64 {
    ticks.saturating_sub(UNIX_EPOCH_TICKS) / TICKS_PER_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_times_become_unix_milliseconds() {
        assert_eq!(filetime_to_unix_ms(UNIX_EPOCH_TICKS), 0);
        assert_eq!(filetime_to_unix_ms(UNIX_EPOCH_TICKS + 10_000), 1);
        assert_eq!(filetime_to_unix_ms(UNIX_EPOCH_TICKS + 19_999), 1);
        // 1 January 2025, midnight UTC.
        assert_eq!(
            filetime_to_unix_ms(133_801_632_000_000_000),
            1_735_689_600_000
        );
    }

    #[test]
    fn no_time_and_times_before_1970_become_zero() {
        assert_eq!(filetime_to_unix_ms(0), 0);
        assert_eq!(filetime_to_unix_ms(UNIX_EPOCH_TICKS - 1), 0);
    }
}
