//! Time, as the panel reads it. The panel never asks Windows what time it
//! is: it asks a clock, so tests can let hours pass in an instant.

use std::time::Instant;

use crate::platform::time::now_unix_ms;

/// A moment: microseconds since the clock started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tick(pub u64);

impl Tick {
    /// Whole milliseconds since the clock started.
    pub const fn millis(self) -> u64 {
        self.0 / 1000
    }

    /// Seconds since the clock started.
    pub fn seconds(self) -> f64 {
        self.0 as f64 / 1_000_000.0
    }
}

/// Tells the time.
pub trait Clock {
    fn now(&self) -> Tick;

    /// The time on the wall, in milliseconds since 1970 in UTC. Unlike
    /// [`Clock::now`] it can jump: the user or Windows can set it.
    fn wall_ms(&self) -> u64;
}

/// Time as it really passes, counted from when the clock was made. It
/// never jumps: changing the date of the PC does not touch it.
#[derive(Debug)]
pub struct SystemClock {
    start: Instant,
}

impl SystemClock {
    pub fn start() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Tick {
        Tick(u64::try_from(self.start.elapsed().as_micros()).unwrap_or(u64::MAX))
    }

    fn wall_ms(&self) -> u64 {
        now_unix_ms()
    }
}

/// A clock that stands still until it is told how much time has passed.
#[cfg(any(test, feature = "dev"))]
#[derive(Debug, Default)]
pub struct ManualClock {
    now: std::cell::Cell<u64>,
    /// The time on the wall when the clock started.
    started: std::cell::Cell<u64>,
}

#[cfg(any(test, feature = "dev"))]
impl ManualClock {
    pub fn advance_ms(&self, ms: u64) {
        self.now
            .set(self.now.get().saturating_add(ms.saturating_mul(1000)));
    }

    /// Sets the time on the wall, in milliseconds since 1970. From here it
    /// goes along with the clock.
    pub fn set_wall_ms(&self, unix_ms: u64) {
        self.started
            .set(unix_ms.saturating_sub(self.now().millis()));
    }
}

#[cfg(any(test, feature = "dev"))]
impl Clock for ManualClock {
    fn now(&self) -> Tick {
        Tick(self.now.get())
    }

    fn wall_ms(&self) -> u64 {
        self.started.get().saturating_add(self.now().millis())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_reads_as_milliseconds_and_seconds() {
        let tick = Tick(1_234_567);
        assert_eq!(tick.millis(), 1234);
        assert!((tick.seconds() - 1.234_567).abs() < 1e-9);
    }

    #[test]
    fn real_time_does_not_run_backwards() {
        let clock = SystemClock::start();
        let first = clock.now();
        assert!(clock.now() >= first);
    }

    #[test]
    fn a_manual_clock_moves_only_when_told() {
        let clock = ManualClock::default();
        assert_eq!(clock.now(), Tick(0));
        clock.advance_ms(16);
        clock.advance_ms(4);
        assert_eq!(clock.now(), Tick(20_000));
        clock.advance_ms(u64::MAX);
        assert_eq!(clock.now(), Tick(u64::MAX));
    }
}
