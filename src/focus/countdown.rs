//! A countdown that can pause: the timer on the system page, and the clock
//! inside a focus session.

use crate::theme::focus as tuning;

/// Where a countdown stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Running,
    Paused,
    /// The whole length has been counted. The countdown stays this way
    /// until it is made longer or replaced.
    Done,
}

/// Counts time towards a length, but only while it runs. It never reads a
/// clock: every call says what time it is, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Countdown {
    length_ms: u64,
    /// What was counted before the current run began.
    banked_ms: u64,
    /// When the current run began; `None` while paused.
    running_since_ms: Option<u64>,
}

impl Countdown {
    /// Starts counting at `now_ms`. A length outside the allowed range is
    /// brought inside it.
    pub fn start(length_ms: u64, now_ms: u64) -> Self {
        Self {
            length_ms: length_ms.clamp(tuning::COUNTDOWN_MIN_MS, tuning::COUNTDOWN_MAX_MS),
            banked_ms: 0,
            running_since_ms: Some(now_ms),
        }
    }

    pub const fn length_ms(&self) -> u64 {
        self.length_ms
    }

    /// Time counted so far, never more than the length. Time that passed
    /// after the end, for example while the computer slept, does not count.
    pub fn elapsed_ms(&self, now_ms: u64) -> u64 {
        let running = self
            .running_since_ms
            .map_or(0, |since| now_ms.saturating_sub(since));
        self.banked_ms.saturating_add(running).min(self.length_ms)
    }

    pub fn remaining_ms(&self, now_ms: u64) -> u64 {
        self.length_ms - self.elapsed_ms(now_ms)
    }

    /// How far along it is, from 0 to 1, for a progress ring.
    pub fn progress(&self, now_ms: u64) -> f32 {
        (self.elapsed_ms(now_ms) as f64 / self.length_ms as f64) as f32
    }

    pub fn phase(&self, now_ms: u64) -> Phase {
        if self.elapsed_ms(now_ms) >= self.length_ms {
            Phase::Done
        } else if self.running_since_ms.is_some() {
            Phase::Running
        } else {
            Phase::Paused
        }
    }

    /// When it will be done if it keeps running, so the host can wait for
    /// that moment instead of checking again and again. `None` while paused.
    pub fn ends_at_ms(&self) -> Option<u64> {
        let since = self.running_since_ms?;
        Some(since.saturating_add(self.length_ms.saturating_sub(self.banked_ms)))
    }

    /// Stops counting. Returns whether anything changed: a countdown that
    /// is paused or done stays as it is.
    pub fn pause(&mut self, now_ms: u64) -> bool {
        if self.phase(now_ms) != Phase::Running {
            return false;
        }
        self.banked_ms = self.elapsed_ms(now_ms);
        self.running_since_ms = None;
        true
    }

    /// Counts on. Returns whether anything changed.
    pub fn resume(&mut self, now_ms: u64) -> bool {
        if self.phase(now_ms) != Phase::Paused {
            return false;
        }
        self.running_since_ms = Some(now_ms);
        true
    }

    /// Makes the countdown longer, up to the longest one allowed. A
    /// countdown that was done runs again from `now_ms`.
    pub fn extend(&mut self, extra_ms: u64, now_ms: u64) {
        // Settle what was counted first: time that passed after the end
        // must not eat into the extension.
        self.banked_ms = self.elapsed_ms(now_ms);
        if self.running_since_ms.is_some() {
            self.running_since_ms = Some(now_ms);
        }
        self.length_ms = self
            .length_ms
            .saturating_add(extra_ms)
            .min(tuning::COUNTDOWN_MAX_MS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::clock::{HOUR_MS, MINUTE_MS, SECOND_MS};

    const START: u64 = 5_000;
    const TEN_MIN: u64 = 10 * MINUTE_MS;

    #[test]
    fn it_counts_down_to_done() {
        let timer = Countdown::start(TEN_MIN, START);
        assert_eq!(timer.length_ms(), TEN_MIN);
        assert_eq!(timer.phase(START), Phase::Running);
        assert_eq!(timer.remaining_ms(START), TEN_MIN);
        assert_eq!(timer.progress(START), 0.0);
        assert_eq!(timer.ends_at_ms(), Some(START + TEN_MIN));

        let halfway = START + TEN_MIN / 2;
        assert_eq!(timer.elapsed_ms(halfway), TEN_MIN / 2);
        assert_eq!(timer.remaining_ms(halfway), TEN_MIN / 2);
        assert_eq!(timer.progress(halfway), 0.5);
        assert_eq!(timer.phase(START + TEN_MIN - 1), Phase::Running);

        assert_eq!(timer.phase(START + TEN_MIN), Phase::Done);
        assert_eq!(timer.remaining_ms(START + TEN_MIN), 0);
        assert_eq!(timer.progress(START + TEN_MIN), 1.0);
    }

    #[test]
    fn time_after_the_end_does_not_count() {
        let timer = Countdown::start(TEN_MIN, START);
        let much_later = START + 3 * HOUR_MS;
        assert_eq!(timer.elapsed_ms(much_later), TEN_MIN);
        assert_eq!(timer.remaining_ms(much_later), 0);
        assert_eq!(timer.progress(much_later), 1.0);
        assert_eq!(timer.phase(much_later), Phase::Done);
    }

    #[test]
    fn a_pause_stops_the_count_and_moves_the_end() {
        let mut timer = Countdown::start(TEN_MIN, START);
        let paused_at = START + 4 * MINUTE_MS;
        assert!(timer.pause(paused_at));
        assert_eq!(timer.phase(paused_at), Phase::Paused);
        assert_eq!(timer.ends_at_ms(), None);
        let resumed_at = paused_at + HOUR_MS;
        assert_eq!(timer.remaining_ms(resumed_at), 6 * MINUTE_MS);
        assert_eq!(timer.phase(resumed_at), Phase::Paused);

        assert!(timer.resume(resumed_at));
        assert_eq!(timer.phase(resumed_at), Phase::Running);
        assert_eq!(timer.ends_at_ms(), Some(resumed_at + 6 * MINUTE_MS));
        assert_eq!(timer.remaining_ms(resumed_at + MINUTE_MS), 5 * MINUTE_MS);
        assert_eq!(timer.phase(resumed_at + 6 * MINUTE_MS), Phase::Done);
    }

    #[test]
    fn pausing_or_resuming_twice_changes_nothing() {
        let mut timer = Countdown::start(TEN_MIN, START);
        assert!(!timer.resume(START + SECOND_MS), "it already runs");
        assert!(timer.pause(START + MINUTE_MS));
        let paused = timer;
        assert!(!timer.pause(START + 2 * MINUTE_MS));
        assert_eq!(timer, paused);
        assert!(timer.resume(START + 3 * MINUTE_MS));
        let running = timer;
        assert!(!timer.resume(START + 4 * MINUTE_MS));
        assert_eq!(timer, running);
    }

    #[test]
    fn a_finished_countdown_cannot_be_paused_or_resumed() {
        let mut timer = Countdown::start(TEN_MIN, START);
        let after = START + TEN_MIN + SECOND_MS;
        assert!(!timer.pause(after));
        assert!(!timer.resume(after));
        assert_eq!(timer.phase(after), Phase::Done);
    }

    #[test]
    fn extending_adds_time_while_running_and_while_paused() {
        let mut timer = Countdown::start(TEN_MIN, START);
        let at = START + 9 * MINUTE_MS;
        timer.extend(5 * MINUTE_MS, at);
        assert_eq!(timer.length_ms(), 15 * MINUTE_MS);
        assert_eq!(timer.remaining_ms(at), 6 * MINUTE_MS);
        assert_eq!(timer.progress(at), 0.6);
        assert_eq!(timer.ends_at_ms(), Some(at + 6 * MINUTE_MS));

        assert!(timer.pause(at + MINUTE_MS));
        timer.extend(5 * MINUTE_MS, at + 2 * MINUTE_MS);
        assert_eq!(timer.phase(at + 2 * MINUTE_MS), Phase::Paused);
        assert_eq!(timer.remaining_ms(at + 2 * MINUTE_MS), 10 * MINUTE_MS);
    }

    #[test]
    fn extending_a_finished_countdown_runs_on_from_now() {
        let mut timer = Countdown::start(TEN_MIN, START);
        // Nobody looked for an hour. The extension still gives five minutes.
        let late = START + TEN_MIN + HOUR_MS;
        timer.extend(5 * MINUTE_MS, late);
        assert_eq!(timer.phase(late), Phase::Running);
        assert_eq!(timer.elapsed_ms(late), TEN_MIN);
        assert_eq!(timer.remaining_ms(late), 5 * MINUTE_MS);
        assert_eq!(timer.ends_at_ms(), Some(late + 5 * MINUTE_MS));
        assert_eq!(timer.phase(late + 5 * MINUTE_MS), Phase::Done);
    }

    #[test]
    fn the_length_stays_within_bounds() {
        let shortest = Countdown::start(0, START);
        assert_eq!(shortest.length_ms(), tuning::COUNTDOWN_MIN_MS);
        let mut longest = Countdown::start(u64::MAX, START);
        assert_eq!(longest.length_ms(), tuning::COUNTDOWN_MAX_MS);
        longest.extend(u64::MAX, START);
        assert_eq!(longest.length_ms(), tuning::COUNTDOWN_MAX_MS);
        assert_eq!(longest.ends_at_ms(), Some(START + tuning::COUNTDOWN_MAX_MS));
    }

    #[test]
    fn a_clock_that_jumps_back_never_counts_backwards() {
        let mut timer = Countdown::start(TEN_MIN, START);
        assert_eq!(timer.elapsed_ms(0), 0);
        assert_eq!(timer.progress(0), 0.0);
        assert!(timer.pause(START + MINUTE_MS));
        assert!(timer.resume(START));
        assert_eq!(timer.elapsed_ms(0), MINUTE_MS);
    }
}
