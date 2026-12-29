//! Times as Windows counts them: in steps of 100 nanoseconds since the
//! start of the year 1601. And the clock of this PC.

use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::System::SystemInformation::GetTickCount64;

/// Steps between the start of 1601 and the start of 1970.
const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;
const TICKS_PER_MS: u64 = 10_000;

/// A Windows time in Unix milliseconds. Zero, which Windows uses for "no
/// time", and anything else before 1970 become zero.
pub const fn filetime_to_unix_ms(ticks: u64) -> u64 {
    ticks.saturating_sub(UNIX_EPOCH_TICKS) / TICKS_PER_MS
}

/// The time on the clock of this PC, in Unix milliseconds.
pub fn now_unix_ms() -> u64 {
    let since_1970 = SystemTime::now().duration_since(UNIX_EPOCH);
    // A clock set before 1970 reads as 1970.
    since_1970.map_or(0, |time| {
        u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
    })
}

/// When Windows last started, in Unix milliseconds, going by the clock of
/// this PC as it is set now. Time spent asleep counts as running.
pub fn started_unix_ms() -> u64 {
    // SAFETY: the call has no preconditions.
    let running_ms = unsafe { GetTickCount64() };
    now_unix_ms().saturating_sub(running_ms)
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

    #[test]
    fn windows_started_before_now_and_after_2020() {
        let now = now_unix_ms();
        let started = started_unix_ms();
        assert!(started <= now);
        // 1 January 2020: any clock that works reads later.
        assert!(started > 1_577_836_800_000);
    }
}
