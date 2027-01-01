//! A value that follows a target which keeps changing, such as a bar of the
//! waveform: a critically damped spring, quicker up than down. It keeps its
//! speed when the target moves, so it never jumps and never kinks.

/// Closer to the target than this, and slower, counts as there.
const NEAR: f32 = 0.004;
const SLOW: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glide {
    value: f32,
    speed: f32,
    target: f32,
}

impl Glide {
    /// A glide that is at rest at `value`.
    pub fn at(value: f32) -> Self {
        Self {
            value,
            speed: 0.0,
            target: value,
        }
    }

    /// Where it is, from 0 to 1.
    pub fn value(&self) -> f32 {
        self.value.clamp(0.0, 1.0)
    }

    /// Whether it still has somewhere to go.
    pub fn is_moving(&self) -> bool {
        self.value != self.target || self.speed != 0.0
    }

    /// Goes on for `seconds` towards the target it had, and then heads for
    /// `target`. `rise` and `fall` are how quickly it goes up and down.
    pub fn step(&mut self, seconds: f32, target: f32, rise: f32, fall: f32) {
        // A clock that stood still or went wrong moves nothing.
        let seconds = if seconds > 0.0 { seconds.min(1.0) } else { 0.0 };
        let quick = if self.target > self.value { rise } else { fall };
        let off = self.value - self.target;
        let pull = self.speed + quick * off;
        let fade = (-quick * seconds).exp();
        self.value = self.target + (off + pull * seconds) * fade;
        self.speed = (self.speed - quick * pull * seconds) * fade;
        if (self.value - self.target).abs() < NEAR && self.speed.abs() < SLOW {
            *self = Self::at(self.target);
        }
        self.target = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 0.033;

    /// The values of the frames after the target is set to `to`.
    fn frames(glide: &mut Glide, to: f32, count: usize) -> Vec<f32> {
        (0..count)
            .map(|_| {
                glide.step(FRAME, to, 28.0, 11.0);
                glide.value()
            })
            .collect()
    }

    #[test]
    fn it_rises_fast_without_a_jump_and_never_overshoots() {
        let mut glide = Glide::at(0.0);
        let seen = frames(&mut glide, 1.0, 20);
        assert_eq!(seen[0], 0.0);
        assert!(seen.windows(2).all(|pair| pair[1] >= pair[0]), "{seen:?}");
        assert!(seen.windows(2).all(|pair| pair[1] - pair[0] < 0.4));
        assert!(seen[6] > 0.9 && seen[19] == 1.0, "{seen:?}");
        assert!(!glide.is_moving());
    }

    #[test]
    fn it_falls_slower_than_it_rises_and_ends_exactly() {
        let mut up = Glide::at(0.0);
        let mut down = Glide::at(1.0);
        let (up, fall) = (frames(&mut up, 1.0, 6), frames(&mut down, 0.0, 6));
        assert!(up[5] > 1.0 - fall[5], "{up:?} {fall:?}");
        assert_eq!(frames(&mut down, 0.0, 40).last(), Some(&0.0));
        assert!(!down.is_moving());
    }

    #[test]
    fn a_stopped_or_broken_clock_moves_nothing() {
        let mut glide = Glide::at(0.5);
        for seconds in [0.0, -1.0, f32::NAN] {
            glide.step(seconds, 1.0, 28.0, 11.0);
            assert_eq!(glide.value(), 0.5);
        }
    }
}
