//! Which month shows, and one month making way for the next: the name on
//! the rail and the grid slide together. Pure: the time comes in with
//! every call.

use crate::calendar::date::Date;
use crate::motion::{Animated, Pace};
use crate::theme::calendar_page::TURN;
use crate::theme::motion::SETTLE_FRACTION;

/// The furthest a month that was asked for can still be away, in months:
/// whoever leafs faster than this sees the last ones go by.
const BEHIND: f32 = 2.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Turn {
    /// The first day of the month that shows or is coming.
    month: Date,
    /// How far below its place that month still is, in months; negative
    /// while it comes from above.
    off: Animated,
    /// The month that leaves when it is not the one next to the month
    /// that comes.
    left: Option<Date>,
}

/// A month on its way, and how far below its place it is, as a share of
/// the room it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shown {
    pub(super) month: Date,
    pub(super) off: f32,
}

impl Turn {
    pub(super) const fn new(day: Date) -> Self {
        Self {
            month: day.first_of_month(),
            off: Animated::new(0.0).with_precision(SETTLE_FRACTION),
            left: None,
        }
    }

    /// Turns to the month of `day`, when it is another one. However far
    /// that is, one month makes way for one other.
    pub(super) fn follow(&mut self, day: Date, now: f64, pace: Pace) {
        let month = day.first_of_month();
        let by = month.months_since(self.month);
        if by == 0 {
            return;
        }
        let before = self.off.sample(now);
        let is_next = by.abs() == 1;
        self.left = (!is_next).then_some(self.month);
        self.month = month;
        let from = if is_next { before.value } else { 0.0 } + by.signum() as f32;
        self.off.set(from.clamp(-BEHIND, BEHIND));
        self.off.launch(now, before.velocity, 0.0, TURN, pace);
    }

    pub(super) fn is_settled(&self, now: f64) -> bool {
        self.off.is_settled(now)
    }

    /// The month that shows, or the two that share the room.
    pub(super) fn showing(&self, now: f64) -> [Option<Shown>; 2] {
        let off = self.off.sample(now).value;
        let at = |step: f32| {
            let month = match self.left {
                Some(left) if step != 0.0 => left,
                _ => self.month.add_months(step as i32),
            };
            Shown {
                month,
                off: off + step,
            }
        };
        let (before, after) = ((-off).floor(), (-off).ceil());
        [Some(at(before)), (after != before).then(|| at(after))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(month: u8, day: u8) -> Date {
        Date::new(2026, month, day).unwrap()
    }

    #[test]
    fn days_of_one_month_move_nothing() {
        let mut turn = Turn::new(day(11, 10));
        turn.follow(day(11, 30), 0.0, Pace::Full);
        assert!(turn.is_settled(0.0));
        assert_eq!(turn.showing(0.0)[0].unwrap().month, day(11, 1));
        assert_eq!(turn.showing(0.0)[1], None);
    }

    /// The two months that show, the one above first.
    fn two(turn: &Turn, now: f64) -> (Shown, Shown) {
        let [Some(above), Some(below)] = turn.showing(now) else {
            panic!("two months show");
        };
        (above, below)
    }

    #[test]
    fn the_next_month_comes_from_below_and_the_old_one_leaves_above() {
        let mut turn = Turn::new(day(11, 30));
        turn.follow(day(12, 1), 0.0, Pace::Full);
        let (november, december) = two(&turn, 0.05);
        assert_eq!((november.month, december.month), (day(11, 1), day(12, 1)));
        assert!(december.off > 0.0 && november.off < 0.0);
        assert!((december.off - november.off - 1.0).abs() < 1e-6);
        let [Some(rest), None] = turn.showing(5.0) else {
            panic!("one month shows");
        };
        assert_eq!((rest.month, rest.off), (day(12, 1), 0.0));
    }

    #[test]
    fn it_can_turn_back_halfway() {
        let mut turn = Turn::new(day(11, 30));
        turn.follow(day(12, 1), 0.0, Pace::Full);
        let before = two(&turn, 0.1);
        turn.follow(day(11, 30), 0.1, Pace::Full);
        let after = two(&turn, 0.1);
        for (one, other) in [(before.0, after.0), (before.1, after.1)] {
            assert_eq!(one.month, other.month);
            assert!((one.off - other.off).abs() < 1e-4);
        }
    }

    #[test]
    fn leafing_on_before_a_month_has_come_does_not_jump() {
        let mut turn = Turn::new(day(10, 30));
        turn.follow(day(11, 1), 0.0, Pace::Full);
        let before = two(&turn, 0.1);
        turn.follow(day(12, 1), 0.1, Pace::Full);
        let after = two(&turn, 0.1);
        assert_eq!(before.0.month, after.0.month);
        assert!((before.0.off - after.0.off).abs() < 1e-4);
    }

    #[test]
    fn a_month_far_away_is_one_turn() {
        let mut turn = Turn::new(day(11, 30));
        turn.follow(day(2, 1), 0.0, Pace::Full);
        let (february, november) = two(&turn, 0.05);
        assert_eq!((february.month, november.month), (day(2, 1), day(11, 1)));
        assert!(february.off < 0.0 && november.off > 0.0);
    }

    #[test]
    fn with_animations_off_it_is_there_at_once() {
        let mut turn = Turn::new(day(11, 30));
        turn.follow(day(12, 1), 0.0, Pace::Reduced);
        assert!(turn.is_settled(0.0));
        assert_eq!(turn.showing(0.0)[0].unwrap().month, day(12, 1));
    }
}
