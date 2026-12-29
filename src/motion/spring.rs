//! A damped spring, solved exactly.
//!
//! The spring pulls a value towards a target. Its movement has a closed
//! form, so where the value is at any moment follows directly from where it
//! was, and how fast, when the spring took hold. No steps are simulated:
//! frame rate, dropped frames and long pauses cannot bend the path or make
//! it unstable.

use std::f64::consts::TAU;

use super::{Pace, Sample, elapsed, finite};
use crate::theme::motion as tokens;

/// Damping this close to 1 is treated as exactly 1. The formulas on either
/// side divide by a difference that vanishes there.
const CRITICAL_BAND: f64 = 1.0e-6;

/// Bounds that keep a careless preset from dividing by zero, standing still
/// or ringing for ever.
const SHORTEST_RESPONSE: f64 = 1.0e-3;
const LONGEST_RESPONSE: f64 = 60.0;
const LEAST_DAMPING: f64 = 0.05;
const MOST_DAMPING: f64 = 20.0;

/// The finest precision a value can ask for, so every movement ends.
const FINEST_PRECISION: f64 = 1.0e-6;

/// How a spring feels: how fast, and how much it overshoots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// Seconds one swing would take without damping. Smaller is faster.
    pub response: f32,
    /// 1.0 arrives as fast as possible without overshoot. Lower values
    /// overshoot and ring, higher values creep in.
    pub damping: f32,
}

/// Where a moving value is relative to its target, and how fast it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Displacement {
    offset: f64,
    velocity: f64,
}

impl Spring {
    pub const fn new(response: f32, damping: f32) -> Self {
        Self { response, damping }
    }

    /// Angular frequency without damping, in radians per second.
    fn frequency(&self) -> f64 {
        let response = f64::from(self.response);
        if response.is_nan() {
            return TAU / SHORTEST_RESPONSE;
        }
        TAU / response.clamp(SHORTEST_RESPONSE, LONGEST_RESPONSE)
    }

    fn damping_ratio(&self) -> f64 {
        let damping = f64::from(self.damping);
        if damping.is_nan() {
            return 1.0;
        }
        damping.clamp(LEAST_DAMPING, MOST_DAMPING)
    }

    /// The displacement `seconds` after the spring took hold of `start`.
    fn after(&self, start: Displacement, seconds: f64) -> Displacement {
        let omega = self.frequency();
        let zeta = self.damping_ratio();
        if (zeta - 1.0).abs() < CRITICAL_BAND {
            critical(omega, start, seconds)
        } else if zeta < 1.0 {
            under(omega, zeta, start, seconds)
        } else {
            over(omega, zeta, start, seconds)
        }
    }

    /// The furthest from the target the value can still get, now or later.
    /// It is the amplitude that holds the spring's energy, and a damped
    /// spring only ever loses energy, so this never grows.
    fn reach(&self, at: Displacement) -> f64 {
        at.offset.hypot(at.velocity / self.frequency())
    }
}

/// Below critical damping: a swing that dies away.
fn under(omega: f64, zeta: f64, start: Displacement, t: f64) -> Displacement {
    let decay = zeta * omega;
    let swing = omega * (1.0 - zeta * zeta).sqrt();
    let envelope = (-decay * t).exp();
    let (sin, cos) = (swing * t).sin_cos();
    let side = (start.velocity + decay * start.offset) / swing;
    Displacement {
        offset: envelope * (start.offset * cos + side * sin),
        velocity: envelope * (start.velocity * cos - (start.offset * swing + decay * side) * sin),
    }
}

/// Critical damping: the fastest approach that does not swing.
fn critical(omega: f64, start: Displacement, t: f64) -> Displacement {
    let envelope = (-omega * t).exp();
    let slope = start.velocity + omega * start.offset;
    Displacement {
        offset: envelope * (start.offset + slope * t),
        velocity: envelope * (start.velocity - omega * slope * t),
    }
}

/// Above critical damping: two decays, one fast and one slow.
fn over(omega: f64, zeta: f64, start: Displacement, t: f64) -> Displacement {
    let spread = zeta + (zeta * zeta - 1.0).sqrt();
    let fast = omega * spread;
    // The two rates multiply to omega squared. Dividing gives the slow one
    // without subtracting two nearly equal numbers.
    let slow = omega / spread;
    let slow_part = (start.velocity + fast * start.offset) / (fast - slow);
    let fast_part = start.offset - slow_part;
    let slow_now = slow_part * (-slow * t).exp();
    let fast_now = fast_part * (-fast * t).exp();
    Displacement {
        offset: slow_now + fast_now,
        velocity: -slow * slow_now - fast * fast_now,
    }
}

/// A value that moves to its target on a spring.
///
/// It can be sent somewhere else at any moment, also in mid-flight: it
/// carries on from where it is, at the speed it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animated {
    target: f32,
    precision: f32,
    flight: Option<Flight>,
}

/// A movement under way: the spring, and the state it took hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flight {
    spring: Spring,
    from: Displacement,
    since: f64,
}

impl Animated {
    /// A value at rest. It counts as arrived within
    /// [`SETTLE_DISTANCE`](tokens::SETTLE_DISTANCE), which suits DIPs.
    pub const fn new(value: f32) -> Self {
        Self {
            target: finite(value),
            precision: tokens::SETTLE_DISTANCE,
            flight: None,
        }
    }

    /// The same value, counting as arrived within `precision` of its target.
    /// Use [`SETTLE_FRACTION`](tokens::SETTLE_FRACTION) for values that run
    /// from 0 to 1.
    pub const fn with_precision(self, precision: f32) -> Self {
        Self { precision, ..self }
    }

    /// Where the value is going, or where it rests.
    pub fn target(&self) -> f32 {
        self.target
    }

    /// The value and its velocity at `now`. Once arrived, exactly the target.
    pub fn sample(&self, now: f64) -> Sample {
        let (value, velocity) = self.state(now);
        Sample {
            value: value as f32,
            velocity: velocity as f32,
        }
    }

    /// Whether the value has arrived and will not move any more. Once true
    /// it stays true, so the host can stop drawing.
    pub fn is_settled(&self, now: f64) -> bool {
        self.displacement(now).is_none()
    }

    /// Puts the value at rest at `value`, without any movement.
    pub fn set(&mut self, value: f32) {
        self.target = finite(value);
        self.flight = None;
    }

    /// Sends the value to `target` on `spring`, keeping its position and
    /// velocity. At a reduced pace it jumps there.
    pub fn retarget(&mut self, now: f64, target: f32, spring: Spring, pace: Pace) {
        let (position, velocity) = self.state(now);
        self.fly(now, position, velocity, target, spring, pace);
    }

    /// Like [`Animated::retarget`], but with a new velocity: that of a
    /// finger letting go, for example.
    pub fn launch(&mut self, now: f64, velocity: f32, target: f32, spring: Spring, pace: Pace) {
        let (position, _) = self.state(now);
        let velocity = f64::from(finite(velocity));
        self.fly(now, position, velocity, target, spring, pace);
    }

    fn fly(
        &mut self,
        now: f64,
        position: f64,
        velocity: f64,
        target: f32,
        spring: Spring,
        pace: Pace,
    ) {
        self.target = finite(target);
        let from = Displacement {
            offset: position - f64::from(self.target),
            velocity,
        };
        self.flight = match pace {
            // A broken clock must not leave the value hanging in the air.
            Pace::Full if now.is_finite() => Some(Flight {
                spring,
                from,
                since: now,
            }),
            Pace::Full | Pace::Reduced => None,
        };
    }

    /// Position and velocity at `now`.
    fn state(&self, now: f64) -> (f64, f64) {
        let target = f64::from(self.target);
        match self.displacement(now) {
            Some(at) => (target + at.offset, at.velocity),
            None => (target, 0.0),
        }
    }

    /// Where the value is relative to its target at `now`, or `None` when it
    /// has arrived for good.
    fn displacement(&self, now: f64) -> Option<Displacement> {
        let flight = self.flight?;
        let at = flight.spring.after(flight.from, elapsed(flight.since, now));
        // `max` also replaces a precision that is not a number.
        let precision = f64::from(self.precision).max(FINEST_PRECISION);
        (flight.spring.reach(at) > precision).then_some(at)
    }
}

#[cfg(test)]
mod solver_tests;
#[cfg(test)]
mod value_tests;
