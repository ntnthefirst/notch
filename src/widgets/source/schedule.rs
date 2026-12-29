//! When a data source may be asked again.
//!
//! A pure model on the millisecond clock: the host passes the time in and
//! asks whether a request is due. A source is never asked more often than
//! its interval, and the interval is never shorter than the minimum, so a
//! widget cannot hammer a server. While a source fails, the wait doubles
//! with each failure.
//!
//! The host keeps the schedule of a widget when the widget's file is
//! replaced and its source stays the same. Otherwise saving a widget over
//! and over would be a way around the interval.

use crate::theme::widgets::{BACKOFF_MAX_MS, REFRESH_MAX_MS, REFRESH_MIN_MS};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schedule {
    interval_ms: u64,
    failures: u32,
    due_ms: u64,
    /// A request is on its way and no second one may start.
    waiting: bool,
}

impl Schedule {
    /// A schedule for a source that has not been asked yet, so it is due at
    /// once. An interval outside the allowed range is brought inside.
    pub fn new(interval_ms: u64) -> Self {
        Self {
            interval_ms: interval_ms.clamp(REFRESH_MIN_MS, REFRESH_MAX_MS),
            failures: 0,
            due_ms: 0,
            waiting: false,
        }
    }

    pub const fn interval_ms(&self) -> u64 {
        self.interval_ms
    }

    /// How often the source has failed in a row.
    pub const fn failures(&self) -> u32 {
        self.failures
    }

    /// When the next request may start.
    pub const fn due_ms(&self) -> u64 {
        self.due_ms
    }

    pub const fn is_due(&self, now_ms: u64) -> bool {
        !self.waiting && now_ms >= self.due_ms
    }

    /// A request went out. Nothing is due until it comes back.
    pub const fn started(&mut self) {
        self.waiting = true;
    }

    /// The request came back with data.
    pub const fn succeeded(&mut self, now_ms: u64) {
        self.waiting = false;
        self.failures = 0;
        self.due_ms = now_ms.saturating_add(self.interval_ms);
    }

    /// The request failed. The next one waits twice as long as the last
    /// wait, up to [`BACKOFF_MAX_MS`], and never less than the interval.
    pub fn failed(&mut self, now_ms: u64) {
        self.waiting = false;
        self.failures = self.failures.saturating_add(1);
        let longest = BACKOFF_MAX_MS.max(self.interval_ms);
        let doubled = 1_u64
            .checked_shl(self.failures)
            .and_then(|factor| self.interval_ms.checked_mul(factor))
            .unwrap_or(longest);
        self.due_ms = now_ms.saturating_add(doubled.min(longest));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::clock::{HOUR_MS, MINUTE_MS};

    const INTERVAL: u64 = 15 * MINUTE_MS;

    #[test]
    fn a_new_source_is_due_at_once() {
        let schedule = Schedule::new(INTERVAL);
        assert!(schedule.is_due(0));
        assert!(schedule.is_due(123_456));
    }

    #[test]
    fn nothing_is_due_while_a_request_is_on_its_way() {
        let mut schedule = Schedule::new(INTERVAL);
        schedule.started();
        assert!(!schedule.is_due(0));
        assert!(!schedule.is_due(u64::MAX));
    }

    #[test]
    fn after_data_the_source_rests_for_its_interval() {
        let mut schedule = Schedule::new(INTERVAL);
        schedule.started();
        schedule.succeeded(1_000);
        assert_eq!(schedule.due_ms(), 1_000 + INTERVAL);
        assert!(!schedule.is_due(1_000));
        assert!(!schedule.is_due(1_000 + INTERVAL - 1));
        assert!(schedule.is_due(1_000 + INTERVAL));
    }

    #[test]
    fn the_interval_cannot_go_below_the_minimum() {
        for asked in [0, 1, 1_000, REFRESH_MIN_MS - 1] {
            assert_eq!(
                Schedule::new(asked).interval_ms(),
                REFRESH_MIN_MS,
                "{asked}"
            );
        }
        assert_eq!(Schedule::new(REFRESH_MIN_MS).interval_ms(), REFRESH_MIN_MS);
        assert_eq!(Schedule::new(u64::MAX).interval_ms(), REFRESH_MAX_MS);

        let mut hasty = Schedule::new(1);
        hasty.started();
        hasty.succeeded(0);
        assert!(!hasty.is_due(REFRESH_MIN_MS - 1));
    }

    #[test]
    fn each_failure_doubles_the_wait() {
        let mut schedule = Schedule::new(INTERVAL);
        let mut now = 0;
        let mut waits = Vec::new();
        for _ in 0..7 {
            schedule.started();
            schedule.failed(now);
            waits.push(schedule.due_ms() - now);
            now = schedule.due_ms();
        }
        assert_eq!(
            waits,
            [
                30 * MINUTE_MS,
                HOUR_MS,
                2 * HOUR_MS,
                4 * HOUR_MS,
                BACKOFF_MAX_MS,
                BACKOFF_MAX_MS,
                BACKOFF_MAX_MS,
            ]
        );
        assert_eq!(schedule.failures(), 7);
    }

    #[test]
    fn a_failing_source_is_asked_less_often_than_a_working_one() {
        let mut schedule = Schedule::new(INTERVAL);
        schedule.started();
        schedule.failed(0);
        assert!(!schedule.is_due(INTERVAL));
        assert!(schedule.is_due(2 * INTERVAL));
    }

    #[test]
    fn data_ends_the_backoff() {
        let mut schedule = Schedule::new(INTERVAL);
        for _ in 0..4 {
            schedule.started();
            schedule.failed(0);
        }
        schedule.started();
        schedule.succeeded(10_000);
        assert_eq!(schedule.failures(), 0);
        assert_eq!(schedule.due_ms(), 10_000 + INTERVAL);
        schedule.started();
        schedule.failed(20_000);
        assert_eq!(schedule.due_ms(), 20_000 + 2 * INTERVAL);
    }

    #[test]
    fn a_long_interval_is_never_shortened_by_the_backoff() {
        let mut schedule = Schedule::new(REFRESH_MAX_MS);
        schedule.started();
        schedule.failed(0);
        assert_eq!(schedule.due_ms(), REFRESH_MAX_MS);
    }

    #[test]
    fn nothing_overflows_at_the_end_of_time() {
        let mut schedule = Schedule::new(INTERVAL);
        for _ in 0..200 {
            schedule.started();
            schedule.failed(u64::MAX - 5);
        }
        assert_eq!(schedule.due_ms(), u64::MAX);
        assert_eq!(schedule.failures(), 200);
        schedule.succeeded(u64::MAX);
        assert_eq!(schedule.due_ms(), u64::MAX);
    }
}
