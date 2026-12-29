//! Tells a push against the top edge from a mere touch.

use super::Moment;
use crate::theme::reveal::{PUSH_LEAK_PER_SECOND, PUSH_SETTLE_MS, PUSH_THRESHOLD};

/// Adds up upward raw mouse movement while the pointer rests on the edge.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Push {
    /// Upward movement collected so far, in raw units.
    sum: f32,
    /// When `sum` was last brought up to date.
    at: Moment,
    /// When the pointer reached the edge.
    arrived: Moment,
}

impl Push {
    /// The pointer has just reached the edge: start from nothing.
    pub fn arrive(&mut self, now: Moment) {
        *self = Self {
            sum: 0.0,
            at: now,
            arrived: now,
        };
    }

    /// Takes one raw report; `up` is negative for movement away from the
    /// edge. Returns whether the movement so far amounts to a push.
    pub fn add(&mut self, now: Moment, up: i32) -> bool {
        if now.since(self.arrived) < u64::from(PUSH_SETTLE_MS) {
            return false;
        }
        let idle_seconds = now.since(self.at) as f32 / 1000.0;
        let kept = (self.sum - PUSH_LEAK_PER_SECOND * idle_seconds).max(0.0);
        self.sum = (kept + up as f32).max(0.0);
        self.at = now;
        self.sum >= PUSH_THRESHOLD
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTLED: u64 = PUSH_SETTLE_MS as u64;
    const FULL: i32 = PUSH_THRESHOLD as i32;

    fn arrived_at_zero() -> Push {
        let mut push = Push::default();
        push.arrive(Moment(0));
        push
    }

    #[test]
    fn one_hard_shove_is_a_push() {
        let mut push = arrived_at_zero();
        assert!(push.add(Moment(SETTLED), FULL));
    }

    #[test]
    fn small_movements_add_up() {
        let mut push = arrived_at_zero();
        let part = FULL / 4 + 2;
        assert!(!push.add(Moment(SETTLED), part));
        assert!(!push.add(Moment(SETTLED + 2), part));
        assert!(!push.add(Moment(SETTLED + 4), part));
        assert!(push.add(Moment(SETTLED + 6), part));
    }

    #[test]
    fn the_tail_of_the_approach_does_not_count() {
        let mut push = arrived_at_zero();
        assert!(!push.add(Moment(0), 10 * FULL));
        assert!(!push.add(Moment(SETTLED - 1), 10 * FULL));
        // Nothing of it is kept for later either.
        assert!(!push.add(Moment(SETTLED), FULL - 1));
    }

    #[test]
    fn a_push_that_is_not_kept_up_fades() {
        let mut push = arrived_at_zero();
        assert!(!push.add(Moment(SETTLED), FULL - 1));
        let faded = SETTLED + (1000.0 * PUSH_THRESHOLD / PUSH_LEAK_PER_SECOND) as u64;
        assert!(!push.add(Moment(faded), FULL - 1));
    }

    #[test]
    fn slow_drift_never_becomes_a_push() {
        let mut push = arrived_at_zero();
        // One unit every 10 ms is half the leak rate.
        let per_step = (PUSH_LEAK_PER_SECOND / 200.0) as i32;
        for step in 0..2000 {
            assert!(!push.add(Moment(SETTLED + step * 10), per_step));
        }
    }

    #[test]
    fn moving_away_takes_back_and_stops_at_nothing() {
        let mut push = arrived_at_zero();
        assert!(!push.add(Moment(SETTLED), FULL - 1));
        assert!(!push.add(Moment(SETTLED), -10 * FULL));
        // The large retreat did not build up a debt.
        assert!(push.add(Moment(SETTLED), FULL));
    }

    #[test]
    fn arriving_again_starts_from_nothing() {
        let mut push = arrived_at_zero();
        assert!(!push.add(Moment(SETTLED), FULL - 1));
        push.arrive(Moment(SETTLED + 1));
        assert!(!push.add(Moment(2 * SETTLED + 1), FULL - 1));
    }

    #[test]
    fn a_clock_that_steps_back_changes_nothing() {
        let mut push = arrived_at_zero();
        assert!(!push.add(Moment(SETTLED + 50), FULL - 1));
        assert!(push.add(Moment(SETTLED), 1));
    }
}
