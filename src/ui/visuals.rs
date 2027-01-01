//! How far each element is into its states.
//!
//! A control does not jump from one look to the next: under the pointer it
//! lightens over a moment, a switch travels. Each of these is a number
//! between 0 and 1 on a spring, kept here per element between frames.

use super::Id;
use super::store::Store;
use crate::motion::{Animated, Glide, Pace, Spring};
use crate::theme::media::{WAVE_BANDS_MAX, WAVE_FALL_SPEED, WAVE_RISE_SPEED};
use crate::theme::motion::{CONTROL, FOLLOW, QUICK, SETTLE_FRACTION};

const TRACKS: usize = 5;

/// The springs of hover, press, focus, on and value, in that order. What
/// answers the pointer is quick; a switch or a selection takes its time
/// and lands with a little life; a value follows without overshooting.
const SPRINGS: [Spring; TRACKS] = [QUICK, QUICK, QUICK, CONTROL, FOLLOW];

/// How far an element is into each of its states. All run from 0 to 1,
/// except `value`, which is whatever the element keeps there: the place of
/// a knob, the share of a bar that is filled.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    /// Under the pointer.
    pub hover: f32,
    /// Held down.
    pub press: f32,
    /// Showing the focus ring.
    pub focus: f32,
    /// Switched on, or selected.
    pub on: f32,
    pub value: f32,
}

impl Levels {
    /// How much the element is being used: under the pointer or held down.
    pub fn active(&self) -> f32 {
        self.hover.max(self.press).clamp(0.0, 1.0)
    }

    const fn array(self) -> [f32; TRACKS] {
        [self.hover, self.press, self.focus, self.on, self.value]
    }

    const fn from_array(levels: [f32; TRACKS]) -> Self {
        let [hover, press, focus, on, value] = levels;
        Self {
            hover,
            press,
            focus,
            on,
            value,
        }
    }
}

/// The levels of every element of the last frame.
#[derive(Default)]
pub(super) struct Visuals {
    store: Store<[Animated; TRACKS]>,
    /// The bars of each waveform, and when they were last drawn.
    bars: Store<(f64, [Glide; WAVE_BANDS_MAX])>,
}

impl Visuals {
    /// Where the levels of `id` are at `now` on their way to `aim`, and
    /// whether any of them is still moving. An element that was not there
    /// in the last frame is at its aim at once. With `direct` the value
    /// does not travel either: it is under the user's hand.
    pub(super) fn levels(
        &mut self,
        id: Id,
        aim: Levels,
        direct: bool,
        now: f64,
        pace: Pace,
    ) -> (Levels, bool) {
        let aims = aim.array();
        let rest = |aim: f32| Animated::new(aim).with_precision(SETTLE_FRACTION);
        let (tracks, fresh) = self.store.get(id, || aims.map(rest));
        let mut shown = [0.0; TRACKS];
        let mut moving = false;
        let value_track = TRACKS - 1;
        for (index, track) in tracks.iter_mut().enumerate() {
            let aim = aims[index];
            if direct && index == value_track {
                track.set(aim);
            } else if !fresh && track.target() != aim {
                track.retarget(now, aim, SPRINGS[index], pace);
            }
            shown[index] = track.sample(now).value;
            moving |= !track.is_settled(now);
        }
        (Levels::from_array(shown), moving)
    }

    /// Where the bars of `id` are at `now` on their way to `bars`, which
    /// they are written into, and whether any is still moving.
    pub(super) fn glide(&mut self, id: Id, bars: &mut [f32], now: f64, pace: Pace) -> bool {
        let (kept, fresh) = self
            .bars
            .get(id, || (now, [Glide::default(); WAVE_BANDS_MAX]));
        let seconds = (now - kept.0) as f32;
        kept.0 = now;
        let mut moving = false;
        for (bar, glide) in bars.iter_mut().zip(&mut kept.1) {
            if fresh || pace == Pace::Reduced {
                *glide = Glide::at(*bar);
            } else {
                glide.step(seconds, *bar, WAVE_RISE_SPEED, WAVE_FALL_SPEED);
            }
            *bar = glide.value();
            moving |= glide.is_moving();
        }
        moving
    }

    pub(super) fn sweep(&mut self) {
        self.bars.sweep();
        self.store.sweep();
    }

    pub(super) fn clear(&mut self) {
        self.bars.clear();
        self.store.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: Id = Id::new("switch");
    const OFF: Levels = Levels {
        hover: 0.0,
        press: 0.0,
        focus: 0.0,
        on: 0.0,
        value: 0.0,
    };
    const ON: Levels = Levels { on: 1.0, ..OFF };

    #[test]
    fn bars_glide_to_what_is_asked_and_then_rest() {
        let mut visuals = Visuals::default();
        let mut bars = [0.0, 0.0];
        assert!(!visuals.glide(ID, &mut bars, 0.0, Pace::Full));
        let mut seen = Vec::new();
        for frame in 1..40 {
            let mut bars = [1.0, 0.0];
            let moving = visuals.glide(ID, &mut bars, f64::from(frame) * 0.033, Pace::Full);
            visuals.sweep();
            seen.push((bars[0], moving));
        }
        assert!(seen[1].0 > 0.0 && seen[1].0 < 1.0 && seen[1].1);
        assert_eq!(seen[38], (1.0, false));
        let mut bars = [0.0, 0.0];
        assert!(!visuals.glide(ID, &mut bars, 2.0, Pace::Reduced));
        assert_eq!(bars, [0.0, 0.0]);
    }

    #[test]
    fn a_new_element_is_where_it_should_be_at_once() {
        let mut visuals = Visuals::default();
        assert_eq!(visuals.levels(ID, ON, false, 0.0, Pace::Full), (ON, false));
    }

    #[test]
    fn a_change_travels_and_then_rests() {
        let mut visuals = Visuals::default();
        visuals.levels(ID, OFF, false, 0.0, Pace::Full);
        visuals.sweep();
        let (start, moving) = visuals.levels(ID, ON, false, 1.0, Pace::Full);
        assert_eq!((start.on, moving), (0.0, true));
        visuals.sweep();
        let (halfway, moving) = visuals.levels(ID, ON, false, 1.1, Pace::Full);
        assert!(halfway.on > 0.0 && halfway.on < 1.0 && moving);
        visuals.sweep();
        assert_eq!(visuals.levels(ID, ON, false, 5.0, Pace::Full), (ON, false));
    }

    #[test]
    fn with_reduced_motion_a_change_lands_at_once() {
        let mut visuals = Visuals::default();
        visuals.levels(ID, OFF, false, 0.0, Pace::Reduced);
        visuals.sweep();
        assert_eq!(
            visuals.levels(ID, ON, false, 1.0, Pace::Reduced),
            (ON, false)
        );
    }

    #[test]
    fn a_value_under_the_hand_does_not_lag() {
        let mut visuals = Visuals::default();
        let at = |value: f32| Levels { value, ..OFF };
        visuals.levels(ID, at(0.2), false, 0.0, Pace::Full);
        visuals.sweep();
        assert_eq!(
            visuals.levels(ID, at(0.9), true, 1.0, Pace::Full),
            (at(0.9), false)
        );
        visuals.sweep();
        // Let go, it travels again.
        let (shown, moving) = visuals.levels(ID, at(0.1), false, 2.0, Pace::Full);
        assert_eq!((shown.value, moving), (0.9, true));
    }

    #[test]
    fn an_element_that_went_away_starts_afresh() {
        let mut visuals = Visuals::default();
        visuals.levels(ID, OFF, false, 0.0, Pace::Full);
        visuals.sweep();
        visuals.sweep();
        assert_eq!(visuals.levels(ID, ON, false, 1.0, Pace::Full), (ON, false));
    }

    #[test]
    fn in_use_is_the_larger_of_hover_and_press() {
        let levels = Levels {
            hover: 0.3,
            press: 0.8,
            ..OFF
        };
        assert_eq!(levels.active(), 0.8);
    }
}
