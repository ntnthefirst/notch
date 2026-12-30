//! Pulling at something on a page with the mouse. A press may turn out
//! to be a pull, wherever it began: also on a control, which then lets go
//! of it. The page says whether there is something to pull; if not, the
//! press goes on as what it was. Pure: the time comes in with every call.

use crate::geometry::Point;
use crate::theme::pages::{SWIPE_DOMINANCE, SWIPE_SLOP, SWIPE_SPEED_WINDOW};

/// Which way a press has gone so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Undecided,
    Sideways,
    /// Up or down, which is something else: dragging the panel away.
    Across,
}

impl Way {
    pub(super) fn of(from: Point, at: Point) -> Self {
        let (dx, dy) = ((at.x - from.x).abs(), (at.y - from.y).abs());
        if dy >= SWIPE_SLOP && dy > dx {
            Self::Across
        } else if dx < SWIPE_SLOP || dx < dy * SWIPE_DOMINANCE {
            Self::Undecided
        } else {
            Self::Sideways
        }
    }
}

/// How fast a pointer goes from left to right, over the last moment.
#[derive(Clone, Copy, Debug)]
pub(super) struct Speed {
    /// Where the pointer was a moment ago and where it is now, each with
    /// its time.
    earlier: (f64, f32),
    latest: (f64, f32),
}

impl Speed {
    pub(super) const fn new(x: f32, now: f64) -> Self {
        Self {
            earlier: (now, x),
            latest: (now, x),
        }
    }

    pub(super) fn follow(&mut self, x: f32, now: f64) {
        if now - self.latest.0 >= SWIPE_SPEED_WINDOW {
            self.earlier = self.latest;
        }
        self.latest = (now, x);
    }

    /// Where the pointer was last seen.
    pub(super) const fn x(&self) -> f32 {
        self.latest.1
    }

    /// The speed at which it lets go, in DIPs per second. A pointer that
    /// rested before it let go throws nothing.
    pub(super) fn at_release(&self, now: f64) -> f32 {
        let span = self.latest.0 - self.earlier.0;
        if span > 0.0 && now - self.latest.0 < SWIPE_SPEED_WINDOW {
            (self.latest.1 - self.earlier.1) / span as f32
        } else {
            0.0
        }
    }
}

/// A press that may become a pull, or is one.
#[derive(Clone, Copy, Debug)]
enum Press {
    Waiting(Point),
    Pulling { from: f32, speed: Speed },
}

/// What a move of the pointer meant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pulled {
    Nothing,
    /// The press that began here has gone sideways: the page may say
    /// whether there is something to pull, and [`Pull::hold`] follows if
    /// there is.
    Begins(Point),
    /// This far to the right of where the pull began.
    By(f32),
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pull(Option<Press>);

impl Pull {
    pub(super) const fn pressed(&mut self, at: Point) {
        self.0 = Some(Press::Waiting(at));
    }

    pub(super) const fn forget(&mut self) {
        self.0 = None;
    }

    /// Whether the page is being pulled at.
    pub(super) const fn is_held(&self) -> bool {
        matches!(self.0, Some(Press::Pulling { .. }))
    }

    /// The page has something to pull: from here on it follows the
    /// pointer one to one.
    pub(super) const fn hold(&mut self, at: Point, now: f64) {
        self.0 = Some(Press::Pulling {
            from: at.x,
            speed: Speed::new(at.x, now),
        });
    }

    pub(super) fn moved(&mut self, at: Point, now: f64) -> Pulled {
        match &mut self.0 {
            None => Pulled::Nothing,
            Some(Press::Pulling { from, speed }) => {
                speed.follow(at.x, now);
                Pulled::By(at.x - *from)
            }
            Some(Press::Waiting(start)) => {
                let start = *start;
                match Way::of(start, at) {
                    Way::Undecided => return Pulled::Nothing,
                    Way::Across => self.forget(),
                    Way::Sideways => {
                        self.forget();
                        return Pulled::Begins(start);
                    }
                }
                Pulled::Nothing
            }
        }
    }

    /// The button came up. Returns how fast the pull was going, if it was
    /// one.
    pub(super) fn released(&mut self, now: f64) -> Option<f32> {
        match self.0.take()? {
            Press::Waiting(_) => None,
            Press::Pulling { speed, .. } => Some(speed.at_release(now)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Point = Point::new(300.0, 100.0);

    fn at(x: f32) -> Point {
        Point::new(x, 100.0)
    }

    #[test]
    fn a_press_that_goes_sideways_asks_the_page_once() {
        let mut pull = Pull::default();
        pull.pressed(START);
        assert_eq!(pull.moved(at(304.0), 0.0), Pulled::Nothing);
        assert_eq!(pull.moved(at(310.0), 0.1), Pulled::Begins(START));
        // The page had nothing to pull.
        assert_eq!(pull.moved(at(350.0), 0.2), Pulled::Nothing);
        assert_eq!(pull.released(0.3), None);
    }

    #[test]
    fn what_is_held_follows_from_where_it_was_taken() {
        let mut pull = Pull::default();
        pull.pressed(START);
        pull.moved(at(310.0), 0.0);
        pull.hold(at(310.0), 0.0);
        assert_eq!(pull.moved(at(290.0), 0.1), Pulled::By(-20.0));
        assert_eq!(pull.moved(at(270.0), 0.2), Pulled::By(-40.0));
        let speed = pull.released(0.2).unwrap();
        assert!((speed + 200.0).abs() < 1.0, "{speed}");
        assert_eq!(pull.moved(at(0.0), 0.3), Pulled::Nothing);
    }

    #[test]
    fn a_pointer_that_rests_first_throws_nothing() {
        let mut pull = Pull::default();
        pull.hold(START, 0.0);
        pull.moved(at(100.0), 0.1);
        assert_eq!(pull.released(1.0), Some(0.0));
    }

    #[test]
    fn up_or_down_is_not_a_pull() {
        let mut pull = Pull::default();
        pull.pressed(START);
        assert_eq!(pull.moved(Point::new(302.0, 130.0), 0.0), Pulled::Nothing);
        assert_eq!(pull.moved(at(400.0), 0.1), Pulled::Nothing);
    }
}
