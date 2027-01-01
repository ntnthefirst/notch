//! When Notch looks for a newer version by itself: once a day at most, not
//! right after the start, and later again after a look that failed. All on
//! the clock on the wall, which goes on while the PC is off.

use super::record::Record;
use crate::theme::updates::{FIRST_LOOK_MS, LOOK_AGAIN_MS, LOOK_EVERY_MS};

/// When the next look is, for an app that started at `started`.
pub fn next(record: &Record, started: u64, now: u64) -> u64 {
    let earliest = started.saturating_add(FIRST_LOOK_MS);
    // A look in the future was written down before the clock was set back.
    // It says nothing any more.
    let Some(tried) = record.tried.filter(|tried| *tried <= now) else {
        return earliest;
    };
    tried.saturating_add(pause(record.failures)).max(earliest)
}

/// How long to leave it after this many looks in a row that failed.
fn pause(failures: u32) -> u64 {
    let Some(doubled) = failures.checked_sub(1) else {
        return LOOK_EVERY_MS;
    };
    let factor = 1_u64.checked_shl(doubled).unwrap_or(u64::MAX);
    LOOK_AGAIN_MS.saturating_mul(factor).min(LOOK_EVERY_MS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::clock::{DAY_MS, HOUR_MS, MINUTE_MS};

    const NOW: u64 = 1_800_000_000_000;

    fn looked(ago: u64, failures: u32) -> Record {
        Record {
            tried: Some(NOW - ago),
            failures,
            ..Record::default()
        }
    }

    #[test]
    fn the_first_look_is_some_minutes_after_the_start() {
        assert_eq!(next(&Record::default(), NOW, NOW), NOW + FIRST_LOOK_MS);
        // However long ago the last one was.
        let late = looked(9 * DAY_MS, 0);
        assert_eq!(next(&late, NOW, NOW), NOW + FIRST_LOOK_MS);
    }

    #[test]
    fn there_is_one_look_a_day_however_often_the_app_starts() {
        let record = looked(HOUR_MS, 0);
        for started in [NOW - 2 * HOUR_MS, NOW - MINUTE_MS, NOW] {
            assert_eq!(next(&record, started, NOW), NOW + DAY_MS - HOUR_MS);
        }
    }

    #[test]
    fn a_failure_is_tried_again_later_and_later() {
        let pauses: Vec<u64> = (1..=7)
            .map(|failures| next(&looked(0, failures), 0, NOW) - NOW)
            .collect();
        let hours = [1, 2, 4, 8, 16, 24, 24].map(|hours| hours * HOUR_MS);
        assert_eq!(pauses, hours);
        assert_eq!(pause(u32::MAX), DAY_MS);
    }

    #[test]
    fn a_clock_that_was_set_back_does_not_end_the_looking() {
        let record = Record {
            tried: Some(NOW + 400 * DAY_MS),
            ..Record::default()
        };
        assert_eq!(next(&record, NOW, NOW), NOW + FIRST_LOOK_MS);
    }
}
