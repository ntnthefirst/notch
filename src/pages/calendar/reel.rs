//! The strip of days as something that moves: it follows a hand or two
//! fingers, coasts on when they let go, and comes to rest with a day in
//! its middle. Pure: the time comes in with every call.
//!
//! Places are counted in DIPs from a day that is known, the anchor. Every
//! time the strip comes to rest that day becomes the one it rests on, so
//! however far it goes the numbers stay small and it never ends.

use crate::calendar::date::Date;
use crate::motion::{Animated, Inertia, Pace};
use crate::theme::calendar_page::{COLUMN, GLIDE, LEAP};
use crate::theme::kit::SCROLL_IDLE;

/// What holds the strip.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    /// Two fingers on a touchpad, which do not say when they let go. They
    /// last moved at this moment.
    Fingers(f64),
    /// The mouse, which took hold of it at this place.
    Hand(f32),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Reel {
    anchor: Date,
    place: Animated,
    coast: Option<Inertia>,
    hold: Option<Hold>,
}

impl Reel {
    /// A strip that rests on `day`.
    pub(super) const fn new(day: Date) -> Self {
        Self {
            anchor: day,
            place: Animated::new(0.0),
            coast: None,
            hold: None,
        }
    }

    fn offset(&self, now: f64) -> f32 {
        match self.coast {
            Some(coast) => coast.sample(now).value,
            None => self.place.sample(now).value,
        }
    }

    fn day_at(&self, place: f32) -> Date {
        self.anchor.add_days((place / COLUMN).round() as i64)
    }

    /// The day nearest to the middle, and how far right of the middle it
    /// is, in DIPs.
    pub(super) fn middle(&self, now: f64) -> (Date, f32) {
        let offset = self.offset(now);
        let day = self.day_at(offset);
        let lies = day.days_since(self.anchor) as f32 * COLUMN;
        (day, lies - offset)
    }

    /// The day that is looked at: where the strip rests or is going, and
    /// the one in the middle while it is held.
    pub(super) fn day(&self, now: f64) -> Date {
        match (self.hold, self.coast) {
            (Some(_), _) => self.day_at(self.offset(now)),
            (None, Some(coast)) => self.anchor.add_days(coast.target_step()),
            (None, None) => self.day_at(self.place.target()),
        }
    }

    /// Whether it stays where it is until somebody moves it.
    pub(super) fn is_settled(&self, now: f64) -> bool {
        self.hold.is_none()
            && self.coast.is_none_or(|coast| coast.is_settled(now))
            && self.place.is_settled(now)
    }

    /// While fingers rest on it nothing moves, but when they have been
    /// still for a moment they count as gone: the time to look again.
    pub(super) fn wake_at(&self) -> Option<f64> {
        match self.hold {
            Some(Hold::Fingers(last)) => Some(last + f64::from(SCROLL_IDLE)),
            _ => None,
        }
    }

    /// Puts it at rest on `day` at once.
    pub(super) fn put(&mut self, day: Date) {
        *self = Self::new(day);
    }

    /// Sends it to `day`. A day far away is not travelled to all the way:
    /// the last stretch says enough.
    pub(super) fn go(&mut self, day: Date, now: f64, pace: Pace) {
        let sample = match self.coast {
            Some(coast) => coast.sample(now),
            None => self.place.sample(now),
        };
        let (nearest, off) = self.middle(now);
        let ahead = nearest.days_since(day).clamp(-LEAP, LEAP);
        self.put(day);
        self.place.set(ahead as f32 * COLUMN - off);
        self.place.launch(now, sample.velocity, 0.0, GLIDE, pace);
    }

    /// Fingers moved it `delta` DIPs further into the future.
    pub(super) fn pan(&mut self, delta: f32, now: f64) {
        let at = self.offset(now);
        self.coast = None;
        self.hold = Some(Hold::Fingers(now));
        self.place
            .set(at + if delta.is_finite() { delta } else { 0.0 });
    }

    /// The mouse took hold of it.
    pub(super) fn grab(&mut self, now: f64) {
        let at = self.offset(now);
        self.coast = None;
        self.hold = Some(Hold::Hand(at));
        self.place.set(at);
    }

    /// The mouse has pulled it `by` DIPs to the right since it took hold.
    pub(super) fn drag(&mut self, by: f32) {
        if let Some(Hold::Hand(from)) = self.hold
            && by.is_finite()
        {
            self.place.set(from - by);
        }
    }

    /// It is let go of while it moves at `velocity` DIPs per second into
    /// the future: it coasts on to a day.
    pub(super) fn release(&mut self, velocity: f32, now: f64, pace: Pace) {
        if self.hold.take().is_none() {
            return;
        }
        let at = self.offset(now);
        self.coast = Some(Inertia::release(now, at, velocity, COLUMN, pace));
    }

    /// Looks after what ends by itself: fingers that stopped moving have
    /// let go, and a strip that came to rest counts from its new day. To
    /// be called before every frame.
    pub(super) fn settle(&mut self, now: f64, pace: Pace) {
        if self.wake_at().is_some_and(|at| now >= at) {
            self.release(0.0, now, pace);
        }
        if self.is_settled(now) {
            self.put(self.day(now));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Date = match Date::new(2026, 11, 10) {
        Some(day) => day,
        None => panic!("no such day"),
    };
    const NOTCH: f32 = 48.0;

    #[test]
    fn it_rests_on_its_day() {
        let reel = Reel::new(DAY);
        assert!(reel.is_settled(0.0));
        assert_eq!(reel.middle(0.0), (DAY, 0.0));
        assert_eq!(reel.day(0.0), DAY);
        assert_eq!(reel.wake_at(), None);
    }

    #[test]
    fn it_travels_to_a_day_and_knows_it_from_the_start() {
        let mut reel = Reel::new(DAY);
        let friday = DAY.add_days(3);
        reel.go(friday, 0.0, Pace::Full);
        assert_eq!(reel.day(0.0), friday);
        assert_eq!(reel.middle(0.0).0, DAY);
        assert!(!reel.is_settled(0.1));
        reel.settle(5.0, Pace::Full);
        assert_eq!(reel.middle(5.0), (friday, 0.0));
    }

    #[test]
    fn a_day_far_away_starts_close_by() {
        let mut reel = Reel::new(DAY);
        let far = DAY.add_days(900);
        reel.go(far, 0.0, Pace::Full);
        assert_eq!(reel.middle(0.0).0, far.add_days(-LEAP));
        reel.go(DAY, 0.0, Pace::Full);
        assert_eq!(reel.middle(0.0).0, DAY.add_days(LEAP));
    }

    #[test]
    fn it_turns_around_from_where_it_is() {
        let mut reel = Reel::new(DAY);
        reel.go(DAY.add_days(6), 0.0, Pace::Full);
        let before = reel.middle(0.1);
        reel.go(DAY.add_days(-2), 0.1, Pace::Full);
        let after = reel.middle(0.1);
        assert_eq!(before.0, after.0);
        assert!((before.1 - after.1).abs() < 0.01, "{before:?} {after:?}");
    }

    #[test]
    fn with_animations_off_it_is_there_at_once() {
        let mut reel = Reel::new(DAY);
        reel.go(DAY.add_days(6), 0.0, Pace::Reduced);
        assert_eq!(reel.middle(0.0), (DAY.add_days(6), 0.0));
        assert!(reel.is_settled(0.0));
    }

    #[test]
    fn fingers_move_it_and_when_they_rest_it_snaps_to_a_day() {
        let mut reel = Reel::new(DAY);
        for step in 0..4 {
            reel.pan(NOTCH / 2.0, f64::from(step) * 0.01);
        }
        let (day, off) = reel.middle(0.03);
        assert_eq!(day, DAY.add_days(2));
        assert_eq!(off, 2.0 * COLUMN - 2.0 * NOTCH);
        // They may still be there: nothing happens yet.
        reel.settle(0.05, Pace::Full);
        assert!(!reel.is_settled(0.05));
        let wake = reel.wake_at().unwrap();
        reel.settle(wake, Pace::Full);
        assert_eq!(reel.day(wake), DAY.add_days(2));
        reel.settle(wake + 5.0, Pace::Full);
        assert_eq!(reel.middle(wake + 5.0), (DAY.add_days(2), 0.0));
    }

    #[test]
    fn a_throw_coasts_on_and_lands_on_a_day() {
        let mut reel = Reel::new(DAY);
        reel.grab(0.0);
        reel.drag(-30.0);
        assert_eq!(reel.middle(0.05).0, DAY.add_days(1));
        reel.release(1_500.0, 0.05, Pace::Full);
        let lands = reel.day(0.05);
        assert!(lands > DAY.add_days(4), "{lands:?}");
        reel.settle(9.0, Pace::Full);
        assert_eq!(reel.middle(9.0), (lands, 0.0));
    }

    #[test]
    fn it_never_ends() {
        let mut reel = Reel::new(DAY);
        let mut now = 0.0;
        for _ in 0..400 {
            reel.grab(now);
            reel.release(4_000.0, now, Pace::Full);
            now += 9.0;
            reel.settle(now, Pace::Full);
            assert_eq!(reel.middle(now).1, 0.0);
        }
        assert!(reel.day(now).year() > 2030);
    }

    #[test]
    fn letting_go_of_what_was_not_held_does_nothing() {
        let mut reel = Reel::new(DAY);
        reel.drag(50.0);
        reel.release(900.0, 0.0, Pace::Full);
        assert_eq!(reel.middle(1.0), (DAY, 0.0));
    }
}
