//! Motion: springs, drags that follow the finger, inertia and rolling digits.
//!
//! Everything here is a closed-form function of time. Nothing reads a clock
//! or steps a simulation: the caller passes the time, in seconds on any
//! monotonic clock, and gets the same answer however often or rarely it
//! asks. Presets and thresholds are in [`crate::theme::motion`].

pub mod drag;
pub mod glide;
pub mod inertia;
pub mod roll;
pub mod spring;

pub use drag::{PageDrag, Pages, Release};
pub use glide::Glide;
pub use inertia::Inertia;
pub use roll::{Cell, Offsets, Roll, RollDirection};
pub use spring::{Animated, Spring};

/// Whether animations play or jump straight to their end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Animations play.
    Full,
    /// Windows has animations turned off: every movement lands at once.
    Reduced,
}

impl Pace {
    /// `reduced` is true when Windows has animations turned off.
    pub const fn from_reduced(reduced: bool) -> Self {
        if reduced { Self::Reduced } else { Self::Full }
    }
}

/// A moving value at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub value: f32,
    /// Change of the value per second.
    pub velocity: f32,
}

/// Longest time any motion is followed, in seconds. Far beyond the end of
/// every animation, and small enough to keep the arithmetic finite.
const LONGEST: f64 = 1.0e9;

/// Seconds from `since` to `now`, kept within what the formulas can take: a
/// clock that stepped back or a broken number counts as no time at all.
fn elapsed(since: f64, now: f64) -> f64 {
    let seconds = now - since;
    if seconds.is_nan() {
        0.0
    } else {
        seconds.clamp(0.0, LONGEST)
    }
}

/// `value`, or zero when it is not a number a position can be.
const fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pace_follows_the_windows_setting() {
        assert_eq!(Pace::from_reduced(true), Pace::Reduced);
        assert_eq!(Pace::from_reduced(false), Pace::Full);
    }

    #[test]
    fn elapsed_time_is_never_negative_or_broken() {
        assert_eq!(elapsed(2.0, 5.0), 3.0);
        assert_eq!(elapsed(5.0, 2.0), 0.0);
        assert_eq!(elapsed(0.0, f64::NAN), 0.0);
        assert_eq!(elapsed(f64::NAN, 1.0), 0.0);
        assert_eq!(elapsed(0.0, f64::INFINITY), LONGEST);
        assert_eq!(elapsed(f64::INFINITY, f64::INFINITY), 0.0);
    }

    #[test]
    fn broken_numbers_become_zero() {
        assert_eq!(finite(4.5), 4.5);
        assert_eq!(finite(f32::NAN), 0.0);
        assert_eq!(finite(f32::NEG_INFINITY), 0.0);
    }
}
