//! What the pointer does on the shell: clicks, drags, swipes and scrolls.
//! Button and wheel reports go in; what the user meant comes out. What a
//! gesture leads to depends on what the panel shows, and is decided
//! elsewhere.

use crate::geometry::Point;
use crate::platform::message::{Axis, Button};
use crate::theme::panel::{
    CLICK_SLOP, SWIPE_DISTANCE, SWIPE_PAUSE_MS, WHEEL_NOTCH, WHEEL_PAUSE_MS,
};

/// The two ways to swipe sideways.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sideways {
    /// Fingers slide to the right, or the wheel tilts left: back.
    Previous,
    /// Fingers slide to the left, or the wheel tilts right: onward.
    Next,
}

/// Something the user did on the shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// The primary button is held and the pointer is this far above where
    /// it went down, in DIPs. Negative when it is below.
    Drag { up: f32 },
    /// The primary button went down and up in one place.
    Click,
    /// The middle button went down and up in one place.
    MiddleClick,
    /// One swipe sideways.
    Swipe(Sideways),
    /// The wheel turned this many notches: positive is away from the user.
    Scroll(i32),
}

/// Follows the pointer from one report to the next.
#[derive(Debug, Default)]
pub struct Gestures {
    primary: Option<Press>,
    middle: Option<Point>,
    turn: Turn,
    slide: Slide,
}

#[derive(Debug)]
struct Press {
    at: Point,
    dragging: bool,
}

impl Gestures {
    /// A button went down on the shell.
    pub fn pressed(&mut self, button: Button, at: Point) {
        match button {
            Button::Primary => {
                self.primary = Some(Press {
                    at,
                    dragging: false,
                });
            }
            Button::Middle => self.middle = Some(at),
        }
    }

    /// The pointer moved.
    pub fn moved(&mut self, at: Point) -> Option<Gesture> {
        let press = self.primary.as_mut()?;
        press.dragging |= !near(press.at, at);
        press.dragging.then_some(Gesture::Drag {
            up: press.at.y - at.y,
        })
    }

    /// A button came up.
    pub fn released(&mut self, button: Button, at: Point) -> Option<Gesture> {
        match button {
            Button::Primary => {
                let press = self.primary.take()?;
                (!press.dragging && near(press.at, at)).then_some(Gesture::Click)
            }
            Button::Middle => {
                let down = self.middle.take()?;
                near(down, at).then_some(Gesture::MiddleClick)
            }
        }
    }

    /// Windows stopped sending the pointer here: whatever was going on is
    /// over, and no click follows.
    pub fn cancelled(&mut self) {
        self.primary = None;
        self.middle = None;
    }

    /// Whether a button is down that went down on the shell. While it is,
    /// the pointer has to stay ours wherever it goes.
    pub fn holding(&self) -> bool {
        self.primary.is_some() || self.middle.is_some()
    }

    /// A wheel turned or fingers slid, at `now` in milliseconds.
    pub fn wheel(&mut self, axis: Axis, delta: i32, now: u64) -> Option<Gesture> {
        match axis {
            Axis::Vertical => {
                let notches = self.turn.add(delta, now);
                (notches != 0).then_some(Gesture::Scroll(notches))
            }
            Axis::Horizontal => self.slide.add(delta, now).map(Gesture::Swipe),
        }
    }
}

fn near(a: Point, b: Point) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= CLICK_SLOP
}

/// Turns of the wheel, counted in whole notches. A touchpad reports small
/// parts of a notch, which add up here.
#[derive(Debug, Default)]
struct Turn {
    rest: i32,
    at: Option<u64>,
}

impl Turn {
    fn add(&mut self, delta: i32, now: u64) -> i32 {
        if paused(self.at, now, WHEEL_PAUSE_MS) {
            self.rest = 0;
        }
        self.at = Some(now);
        let total = self.rest.saturating_add(delta);
        self.rest = total % WHEEL_NOTCH;
        total / WHEEL_NOTCH
    }
}

/// A slide sideways. It counts once, however long the fingers keep
/// coasting, and only a pause makes room for the next one.
#[derive(Debug, Default)]
struct Slide {
    travelled: i32,
    at: Option<u64>,
    spent: bool,
}

impl Slide {
    fn add(&mut self, delta: i32, now: u64) -> Option<Sideways> {
        if paused(self.at, now, SWIPE_PAUSE_MS) {
            self.travelled = 0;
            self.spent = false;
        }
        self.at = Some(now);
        if self.spent {
            return None;
        }
        self.travelled = self.travelled.saturating_add(delta);
        if self.travelled.abs() < SWIPE_DISTANCE {
            return None;
        }
        self.spent = true;
        Some(if self.travelled > 0 {
            Sideways::Next
        } else {
            Sideways::Previous
        })
    }
}

fn paused(last: Option<u64>, now: u64, pause: u32) -> bool {
    last.is_some_and(|last| now.saturating_sub(last) > u64::from(pause))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Point = Point::new(100.0, 20.0);

    #[test]
    fn down_and_up_in_one_place_is_a_click() {
        let mut gestures = Gestures::default();
        gestures.pressed(Button::Primary, DOWN);
        assert!(gestures.holding());
        assert_eq!(gestures.moved(Point::new(102.0, 21.0)), None);
        assert_eq!(
            gestures.released(Button::Primary, Point::new(102.0, 21.0)),
            Some(Gesture::Click)
        );
        assert!(!gestures.holding());
    }

    #[test]
    fn moving_away_while_holding_is_a_drag_and_never_a_click() {
        let mut gestures = Gestures::default();
        gestures.pressed(Button::Primary, DOWN);
        assert_eq!(
            gestures.moved(Point::new(100.0, 10.0)),
            Some(Gesture::Drag { up: 10.0 })
        );
        // Back at the start it is still the same drag.
        assert_eq!(gestures.moved(DOWN), Some(Gesture::Drag { up: 0.0 }));
        assert_eq!(
            gestures.moved(Point::new(100.0, 26.0)),
            Some(Gesture::Drag { up: -6.0 })
        );
        assert_eq!(gestures.released(Button::Primary, DOWN), None);
    }

    #[test]
    fn moving_without_a_button_is_nothing() {
        let mut gestures = Gestures::default();
        assert_eq!(gestures.moved(Point::new(1.0, 1.0)), None);
        assert_eq!(gestures.released(Button::Primary, DOWN), None);
        assert_eq!(gestures.released(Button::Middle, DOWN), None);
    }

    #[test]
    fn the_middle_button_clicks_on_its_own() {
        let mut gestures = Gestures::default();
        gestures.pressed(Button::Middle, DOWN);
        assert_eq!(gestures.moved(Point::new(300.0, 300.0)), None);
        assert_eq!(
            gestures.released(Button::Middle, Point::new(300.0, 300.0)),
            None
        );
        gestures.pressed(Button::Middle, DOWN);
        assert_eq!(
            gestures.released(Button::Middle, DOWN),
            Some(Gesture::MiddleClick)
        );
    }

    #[test]
    fn losing_the_pointer_ends_a_press_without_a_click() {
        let mut gestures = Gestures::default();
        gestures.pressed(Button::Primary, DOWN);
        gestures.pressed(Button::Middle, DOWN);
        gestures.cancelled();
        assert!(!gestures.holding());
        assert_eq!(gestures.released(Button::Primary, DOWN), None);
        assert_eq!(gestures.released(Button::Middle, DOWN), None);
    }

    #[test]
    fn a_mouse_wheel_scrolls_one_notch_at_a_time() {
        let mut gestures = Gestures::default();
        let scroll = |g: &mut Gestures, delta, now| g.wheel(Axis::Vertical, delta, now);
        assert_eq!(scroll(&mut gestures, 120, 0), Some(Gesture::Scroll(1)));
        assert_eq!(scroll(&mut gestures, -240, 50), Some(Gesture::Scroll(-2)));
    }

    #[test]
    fn a_touchpad_adds_up_to_notches_and_a_pause_drops_the_rest() {
        let mut gestures = Gestures::default();
        let scroll = |g: &mut Gestures, delta, now| g.wheel(Axis::Vertical, delta, now);
        assert_eq!(scroll(&mut gestures, 50, 0), None);
        assert_eq!(scroll(&mut gestures, 50, 10), None);
        assert_eq!(scroll(&mut gestures, 50, 20), Some(Gesture::Scroll(1)));
        // 30 is left over. After a pause it no longer counts.
        assert_eq!(scroll(&mut gestures, 100, 1000), None);
        assert_eq!(scroll(&mut gestures, -100, 1010), None);
        assert_eq!(scroll(&mut gestures, -130, 1020), Some(Gesture::Scroll(-1)));
    }

    #[test]
    fn a_slide_sideways_is_one_swipe_however_long_it_coasts() {
        let mut gestures = Gestures::default();
        let slide = |g: &mut Gestures, delta, now| g.wheel(Axis::Horizontal, delta, now);
        assert_eq!(slide(&mut gestures, 40, 0), None);
        assert_eq!(slide(&mut gestures, 40, 10), None);
        assert_eq!(
            slide(&mut gestures, 40, 20),
            Some(Gesture::Swipe(Sideways::Next))
        );
        for step in 0..30 {
            assert_eq!(slide(&mut gestures, 40, 30 + step * 10), None);
        }
        // After a pause the next slide counts again, here the other way.
        assert_eq!(
            slide(&mut gestures, -120, 2000),
            Some(Gesture::Swipe(Sideways::Previous))
        );
    }

    #[test]
    fn each_tilt_of_a_wheel_is_a_swipe() {
        let mut gestures = Gestures::default();
        for click in 0..3 {
            assert_eq!(
                gestures.wheel(Axis::Horizontal, -120, click * 300),
                Some(Gesture::Swipe(Sideways::Previous))
            );
        }
    }

    #[test]
    fn a_slide_too_short_to_count_is_forgotten_after_a_pause() {
        let mut gestures = Gestures::default();
        assert_eq!(gestures.wheel(Axis::Horizontal, 100, 0), None);
        assert_eq!(gestures.wheel(Axis::Horizontal, 100, 1000), None);
    }
}
