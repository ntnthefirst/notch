//! The shape of the shell on its way from one state to the next.
//!
//! Hidden, the shell is a small notch of no height: it slides out of the
//! top of the screen and back in. Between the small notch and the open
//! panel every measure moves on the same spring, so the shape stays one
//! piece all the way.

use crate::motion::{Animated, Pace, Spring};
use crate::reveal::Target;
use crate::shell::ShellGeometry;
use crate::theme::motion::{CLOSE, OPEN};

/// The measures of the shell, each on its own spring.
#[derive(Clone, Debug)]
pub struct Morph {
    width: Animated,
    height: Animated,
    corner: Animated,
    shoulder: Animated,
    target: Target,
}

/// The shell at rest for this target, with its body starting at x = 0.
fn at_rest(target: Target) -> ShellGeometry {
    match target {
        Target::Hidden => ShellGeometry {
            height: 0.0,
            ..ShellGeometry::small(0.0)
        },
        Target::Small => ShellGeometry::small(0.0),
        Target::Open => ShellGeometry::open(0.0),
    }
}

impl Morph {
    /// A shell at rest in the shape of `target`.
    pub fn new(target: Target) -> Self {
        let rest = at_rest(target);
        Self {
            width: Animated::new(rest.width),
            height: Animated::new(rest.height),
            corner: Animated::new(rest.corner),
            shoulder: Animated::new(rest.shoulder),
            target,
        }
    }

    /// Sends the shell to the shape of `target`, from wherever it is at
    /// `now`, in seconds. Growing has a little overshoot, shrinking has
    /// none, so nothing wobbles against the edge of the screen.
    pub fn go(&mut self, now: f64, target: Target, pace: Pace) {
        let spring: Spring = if target > self.target { OPEN } else { CLOSE };
        let rest = at_rest(target);
        self.width.retarget(now, rest.width, spring, pace);
        self.height.retarget(now, rest.height, spring, pace);
        self.corner.retarget(now, rest.corner, spring, pace);
        self.shoulder.retarget(now, rest.shoulder, spring, pace);
        self.target = target;
    }

    /// The shell at `now`, hanging around `centre`.
    pub fn shape(&self, now: f64, centre: f32) -> ShellGeometry {
        let width = self.width.sample(now).value.max(0.0);
        ShellGeometry {
            left: centre - width / 2.0,
            width,
            height: self.height.sample(now).value.max(0.0),
            corner: self.corner.sample(now).value.max(0.0),
            shoulder: self.shoulder.sample(now).value.max(0.0),
        }
    }

    /// Whether the shell has arrived and will not move any more.
    pub fn is_settled(&self, now: f64) -> bool {
        self.width.is_settled(now)
            && self.height.is_settled(now)
            && self.corner.is_settled(now)
            && self.shoulder.is_settled(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::shell::{OPEN_HEIGHT, OPEN_WIDTH, SMALL_HEIGHT, SMALL_WIDTH};

    const CENTRE: f32 = 400.0;

    #[test]
    fn at_rest_it_has_the_shape_of_its_target() {
        let small = Morph::new(Target::Small);
        assert!(small.is_settled(0.0));
        assert_eq!(small.shape(0.0, CENTRE), ShellGeometry::small(296.0));
        let open = Morph::new(Target::Open);
        assert_eq!(open.shape(5.0, CENTRE), ShellGeometry::open(40.0));
    }

    #[test]
    fn hidden_is_a_notch_without_height() {
        let hidden = Morph::new(Target::Hidden).shape(0.0, CENTRE);
        assert_eq!(hidden.height, 0.0);
        assert_eq!(hidden.width, SMALL_WIDTH);
        assert_eq!(hidden.left, 296.0);
    }

    #[test]
    fn it_slides_out_and_arrives_as_the_small_notch() {
        let mut morph = Morph::new(Target::Hidden);
        morph.go(1.0, Target::Small, Pace::Full);
        assert!(!morph.is_settled(1.0));
        assert_eq!(morph.shape(1.0, CENTRE).height, 0.0);
        let midway = morph.shape(1.1, CENTRE);
        assert!(midway.height > 0.0 && midway.height < SMALL_HEIGHT + 1.0);
        assert_eq!(midway.width, SMALL_WIDTH);
        assert!(morph.is_settled(4.0));
        assert_eq!(morph.shape(4.0, CENTRE), ShellGeometry::small(296.0));
    }

    #[test]
    fn opening_stays_centred_and_overshoots_only_a_little() {
        let mut morph = Morph::new(Target::Small);
        morph.go(0.0, Target::Open, Pace::Full);
        let (mut widest, mut tallest) = (0.0f32, 0.0f32);
        for step in 0..300 {
            let shape = morph.shape(f64::from(step) * 0.01, CENTRE);
            assert!((shape.left + shape.width / 2.0 - CENTRE).abs() < 1e-3);
            widest = widest.max(shape.width);
            tallest = tallest.max(shape.height);
        }
        assert!(widest > OPEN_WIDTH && widest < OPEN_WIDTH + 16.0);
        assert!(tallest > OPEN_HEIGHT && tallest < OPEN_HEIGHT + 8.0);
        assert_eq!(morph.shape(3.0, CENTRE), ShellGeometry::open(40.0));
    }

    #[test]
    fn closing_never_dips_below_where_it_is_going() {
        let mut morph = Morph::new(Target::Open);
        morph.go(0.0, Target::Small, Pace::Full);
        for step in 0..300 {
            let shape = morph.shape(f64::from(step) * 0.01, CENTRE);
            assert!(shape.width >= SMALL_WIDTH - 0.01);
            assert!(shape.height >= SMALL_HEIGHT - 0.01);
        }
        assert!(morph.is_settled(3.0));
    }

    #[test]
    fn turning_round_in_mid_flight_carries_on_from_where_it_is() {
        let mut morph = Morph::new(Target::Small);
        morph.go(0.0, Target::Open, Pace::Full);
        let before = morph.shape(0.1, CENTRE);
        morph.go(0.1, Target::Small, Pace::Full);
        let after = morph.shape(0.1, CENTRE);
        assert!((before.width - after.width).abs() < 1e-3);
        assert!((before.height - after.height).abs() < 1e-3);
        assert!(morph.is_settled(5.0));
        assert_eq!(morph.shape(5.0, CENTRE), ShellGeometry::small(296.0));
    }

    #[test]
    fn with_animations_off_it_is_there_at_once() {
        let mut morph = Morph::new(Target::Hidden);
        morph.go(2.0, Target::Open, Pace::Reduced);
        assert!(morph.is_settled(2.0));
        assert_eq!(morph.shape(2.0, CENTRE), ShellGeometry::open(40.0));
    }
}
