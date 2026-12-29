//! Coasting after a finger lets go of a strip that scrolls without end, and
//! coming to rest on a grid step.
//!
//! A released strip slows down like something sliding against friction: it
//! loses the same share of its speed in every moment. Left to itself it
//! would stop anywhere. So the grid step nearest to that natural stopping
//! point is picked the moment the finger lets go, and a pull that starts at
//! nothing and grows smoothly is blended in to carry the strip exactly
//! there. The start matches the finger's speed and the end is exact; there
//! is no second movement at the end to snap it into place.

use super::{Pace, Sample, elapsed, finite};
use crate::theme::motion as tokens;

/// One coast, from the moment the finger lets go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inertia {
    from: f64,
    /// Speed at release, in DIPs per second.
    velocity: f64,
    /// How far the landing was moved from the natural stopping point.
    pull: f64,
    target: f64,
    step: i64,
    since: f64,
}

impl Inertia {
    /// The finger lets go at `now`, with the strip at `position` moving at
    /// `velocity` DIPs per second. Grid lines lie every `grid` DIPs, with one
    /// at zero. At a reduced pace the strip is on its grid line at once.
    pub fn release(now: f64, position: f32, velocity: f32, grid: f32, pace: Pace) -> Self {
        let from = f64::from(finite(position));
        let top = tokens::INERTIA_MAX_SPEED;
        let velocity = f64::from(finite(velocity).clamp(-top, top));
        let rest = from + velocity / friction();
        let (step, target) = nearest_line(rest, grid);
        // A broken clock must not leave the strip coasting for ever. With no
        // speed and no pull it counts as arrived from the first moment.
        let coasts = pace == Pace::Full && now.is_finite();
        Self {
            from,
            velocity: if coasts { velocity } else { 0.0 },
            pull: if coasts { target - rest } else { 0.0 },
            target,
            step,
            since: now,
        }
    }

    /// Where the strip comes to rest: exactly on a grid line.
    pub fn target(&self) -> f32 {
        self.target as f32
    }

    /// Which grid line that is, counted from the one at zero. On a week
    /// strip this is the day, without any rounding of positions.
    pub fn target_step(&self) -> i64 {
        self.step
    }

    /// Position and velocity at `now`. Once at rest, exactly the target.
    pub fn sample(&self, now: f64) -> Sample {
        if self.is_settled(now) {
            return Sample {
                value: self.target(),
                velocity: 0.0,
            };
        }
        let t = elapsed(self.since, now);
        let k = friction();
        let fade = (-k * t).exp();
        let coasted = self.velocity / k * -(-k * t).exp_m1();
        let pulled = self.pull * (1.0 - (1.0 + k * t) * fade);
        Sample {
            value: (self.from + coasted + pulled) as f32,
            velocity: (fade * (self.velocity + self.pull * k * k * t)) as f32,
        }
    }

    /// Whether the strip has come to rest. Once true it stays true.
    pub fn is_settled(&self, now: f64) -> bool {
        self.left_at(elapsed(self.since, now)) <= f64::from(tokens::SETTLE_DISTANCE)
    }

    /// The most the strip can still be away from its target after `t`
    /// seconds. Both parts of the movement are counted as if they pushed the
    /// same way, which makes this a bound that only ever shrinks.
    fn left_at(&self, t: f64) -> f64 {
        let k = friction();
        (-k * t).exp() * (self.velocity.abs() / k + self.pull.abs() * (1.0 + k * t))
    }
}

fn friction() -> f64 {
    f64::from(tokens::INERTIA_FRICTION)
}

/// The grid line nearest to `position`: its number and where it lies.
/// Without a usable grid the strip rests where it stops.
fn nearest_line(position: f64, grid: f32) -> (i64, f64) {
    let grid = f64::from(grid);
    if !grid.is_finite() || grid <= 0.0 {
        return (0, position);
    }
    let step = (position / grid).round();
    (step as i64, step * grid)
}

#[cfg(test)]
mod tests;
