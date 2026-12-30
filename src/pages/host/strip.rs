//! The strip of pages: where it is, which page it rests on or travels
//! to, and the swipe that moves it. Pure: the time comes in with every
//! call.

use crate::geometry::Point;
use crate::media::gestures::{Action as Swiped, Gestures};
use crate::motion::{Animated, Pace, PageDrag, Pages};
use crate::theme::motion::PAGE;
use crate::theme::pages::{SLIDE_REST, SWIPE_DOMINANCE, SWIPE_SLOP, SWIPE_SPEED_WINDOW};

/// A press on the open panel beside every control. It may turn into a
/// swipe.
#[derive(Clone, Copy, Debug)]
struct Press {
    start: Point,
    /// Set once the press has become a swipe.
    drag: Option<PageDrag>,
    /// Where the pointer was a moment ago and where it is now, each with
    /// its time: what the speed of the swipe is measured between.
    earlier: (f64, f32),
    latest: (f64, f32),
}

/// What a move of the pointer meant to the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Moved {
    /// Nothing: the move is for the elements under the pointer.
    Passed,
    /// The strip follows the pointer.
    Swiping,
}

pub(super) struct Strip {
    /// How far the strip is pulled along, in DIPs.
    position: Animated,
    pages: Pages,
    /// The page the strip rests on or travels to.
    current: usize,
    press: Option<Press>,
    /// Sideways scrolling, which turns one page per swipe as it changes
    /// one track on the small notch.
    wheel: Gestures,
}

impl Default for Strip {
    fn default() -> Self {
        Self {
            position: Animated::new(0.0),
            pages: Pages {
                width: 1.0,
                count: 1,
            },
            current: 0,
            press: None,
            wheel: Gestures::new(),
        }
    }
}

impl Strip {
    pub(super) const fn current(&self) -> usize {
        self.current
    }

    /// Takes over the width of a page and how many there are. The strip
    /// stays on its page, also when the width changed under it.
    pub(super) fn resize(&mut self, width: f32, count: usize) {
        let pages = Pages {
            width,
            count: count.max(1),
        };
        if pages == self.pages {
            return;
        }
        self.pages = pages;
        self.current = self.current.min(pages.count - 1);
        self.press = None;
        self.position.set(pages.position(self.current));
    }

    /// Takes over how many pages there are, at the width it has.
    pub(super) fn recount(&mut self, count: usize) {
        self.resize(self.pages.width, count);
    }

    /// Puts the strip on `page` at once, as when the panel opens on it.
    pub(super) fn jump(&mut self, page: usize) {
        self.current = page.min(self.pages.count - 1);
        self.press = None;
        self.position.set(self.pages.position(self.current));
    }

    /// Sends the strip to `page`. Returns whether that is another page.
    pub(super) fn go_to(&mut self, page: usize, now: f64, pace: Pace) -> bool {
        let page = page.min(self.pages.count - 1);
        let changed = page != self.current;
        self.current = page;
        let target = self.pages.position(page);
        self.position.retarget(now, target, PAGE, pace);
        changed
    }

    /// Where the strip is at `now`, in pages: 1.5 is halfway between the
    /// second page and the third.
    pub(super) fn at(&self, now: f64) -> f32 {
        self.position.sample(now).value / self.pages.width.max(1.0)
    }

    /// Whether a swipe is going on.
    pub(super) fn is_swiping(&self) -> bool {
        self.press.is_some_and(|press| press.drag.is_some())
    }

    /// Whether the strip lies still on a page and nothing holds it.
    pub(super) fn is_resting(&self, now: f64) -> bool {
        let off = self.position.sample(now).value - self.pages.position(self.current);
        !self.is_swiping() && self.position.is_settled(now) && off.abs() <= SLIDE_REST
    }

    /// The pages that show at `now`: the one the strip rests on, or the
    /// two it lies between.
    pub(super) fn showing(&self, now: f64) -> [Option<usize>; 2] {
        if self.is_resting(now) {
            return [Some(self.current), None];
        }
        let last = self.pages.count - 1;
        let at = self.at(now).clamp(0.0, last as f32);
        let (before, after) = (at.floor() as usize, at.ceil() as usize);
        [Some(before), (after != before).then_some(after)]
    }

    /// The main button went down beside every control.
    pub(super) fn pressed(&mut self, at: Point, now: f64) {
        self.press = Some(Press {
            start: at,
            drag: None,
            earlier: (now, at.x),
            latest: (now, at.x),
        });
    }

    /// The pointer moved. Once it has gone far enough sideways the press
    /// is a swipe, and the strip follows it one to one.
    pub(super) fn moved(&mut self, at: Point, now: f64) -> Moved {
        let Some(press) = self.press.as_mut() else {
            return Moved::Passed;
        };
        let (dx, dy) = (at.x - press.start.x, at.y - press.start.y);
        if press.drag.is_none() {
            if dy.abs() >= SWIPE_SLOP && dy.abs() > dx.abs() {
                // Up or down is something else: dragging the panel away.
                self.press = None;
                return Moved::Passed;
            }
            if dx.abs() < SWIPE_SLOP || dx.abs() < dy.abs() * SWIPE_DOMINANCE {
                return Moved::Passed;
            }
            let from = self.position.sample(now).value;
            press.drag = Some(PageDrag::begin(self.pages, from));
            // The strip starts where the pointer is now, not a slop back.
            press.start = at;
            press.earlier = (now, at.x);
        }
        if now - press.latest.0 >= SWIPE_SPEED_WINDOW {
            press.earlier = press.latest;
        }
        press.latest = (now, at.x);
        if let Some(drag) = press.drag {
            self.position.set(drag.position(at.x - press.start.x));
        }
        Moved::Swiping
    }

    /// The button came up, or the pointer was lost. Returns whether a
    /// swipe ended with it, and the strip now travels to a page.
    pub(super) fn released(&mut self, now: f64, pace: Pace) -> bool {
        let Some(press) = self.press.take() else {
            return false;
        };
        let Some(drag) = press.drag else {
            return false;
        };
        let translation = press.latest.1 - press.start.x;
        let span = press.latest.0 - press.earlier.0;
        // A pointer that rested before it let go throws nothing.
        let fresh = now - press.latest.0 < SWIPE_SPEED_WINDOW;
        let velocity = if span > 0.0 && fresh {
            (press.latest.1 - press.earlier.1) / span as f32
        } else {
            0.0
        };
        let release = drag.release(translation, velocity);
        self.current = release.page;
        self.position.set(release.position);
        let target = self.pages.position(release.page);
        self.position
            .launch(now, release.velocity, target, PAGE, pace);
        true
    }

    /// The wheel turned sideways by `dx`, in the units of Windows. One
    /// swipe turns one page, however long it coasts. Returns whether the
    /// strip now travels to another page.
    pub(super) fn scrolled(&mut self, dx: i32, now: f64, now_ms: u64, pace: Pace) -> bool {
        let step = match self.wheel.scrolled_sideways(dx, now_ms) {
            Some(Swiped::NextTrack) => 1,
            Some(Swiped::PreviousTrack) => -1,
            _ => return false,
        };
        self.step(step, false, now, pace)
    }

    /// Goes `by` pages on. Past the ends it stays, or with `around` goes
    /// on at the other end.
    pub(super) fn step(&mut self, by: isize, around: bool, now: f64, pace: Pace) -> bool {
        let count = self.pages.count as isize;
        let wanted = self.current as isize + by;
        let page = if around {
            wanted.rem_euclid(count)
        } else {
            wanted.clamp(0, count - 1)
        };
        self.go_to(page.unsigned_abs(), now, pace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f32 = 720.0;

    fn strip(count: usize) -> Strip {
        let mut strip = Strip::default();
        strip.resize(WIDTH, count);
        strip
    }

    fn at(x: f32) -> Point {
        Point::new(x, 100.0)
    }

    #[test]
    fn it_starts_at_rest_on_the_first_page() {
        let strip = strip(3);
        assert_eq!(strip.current(), 0);
        assert_eq!(strip.at(0.0), 0.0);
        assert!(strip.is_resting(0.0));
    }

    #[test]
    fn going_to_a_page_travels_there_and_comes_to_rest() {
        let mut strip = strip(3);
        assert!(strip.go_to(2, 0.0, Pace::Full));
        assert_eq!(strip.current(), 2);
        assert!(!strip.is_resting(0.05));
        let on_the_way = strip.at(0.1);
        assert!(on_the_way > 0.0 && on_the_way < 2.0, "{on_the_way}");
        assert_eq!(strip.at(5.0), 2.0);
        assert!(strip.is_resting(5.0));
        assert!(!strip.go_to(2, 6.0, Pace::Full));
    }

    #[test]
    fn on_the_way_two_pages_show_and_at_rest_one() {
        let mut strip = strip(4);
        assert_eq!(strip.showing(0.0), [Some(0), None]);
        strip.go_to(2, 0.0, Pace::Full);
        let [before, after] = strip.showing(0.05);
        assert_eq!(after, before.map(|page| page + 1));
        assert_eq!(strip.showing(9.0), [Some(2), None]);
        // Pulled past the last page, only that page shows.
        strip.jump(3);
        strip.pressed(at(600.0), 10.0);
        strip.moved(at(590.0), 10.1);
        strip.moved(at(400.0), 10.2);
        assert!(strip.is_swiping());
        assert_eq!(strip.showing(10.2), [Some(3), None]);
    }

    #[test]
    fn with_animations_off_a_page_is_there_at_once() {
        let mut strip = strip(3);
        strip.go_to(1, 0.0, Pace::Reduced);
        assert_eq!(strip.at(0.0), 1.0);
        assert!(strip.is_resting(0.0));
    }

    #[test]
    fn a_press_becomes_a_swipe_only_after_some_way_sideways() {
        let mut strip = strip(3);
        strip.pressed(at(300.0), 0.0);
        assert_eq!(strip.moved(at(296.0), 0.01), Moved::Passed);
        assert_eq!(strip.at(0.01), 0.0);
        assert_eq!(strip.moved(at(290.0), 0.02), Moved::Swiping);
        // From there the strip follows the pointer one to one.
        assert_eq!(strip.moved(at(190.0), 0.03), Moved::Swiping);
        assert_eq!(strip.at(0.03), 100.0 / WIDTH);
        assert!(!strip.is_resting(0.03));
    }

    #[test]
    fn a_press_that_goes_up_or_down_never_becomes_a_swipe() {
        let mut strip = strip(3);
        strip.pressed(at(300.0), 0.0);
        assert_eq!(strip.moved(Point::new(303.0, 60.0), 0.01), Moved::Passed);
        assert_eq!(strip.moved(at(100.0), 0.02), Moved::Passed);
        assert!(!strip.released(0.03, Pace::Full));
    }

    #[test]
    fn a_swipe_past_the_middle_settles_on_the_next_page() {
        let mut strip = strip(3);
        strip.pressed(at(600.0), 0.0);
        strip.moved(at(590.0), 0.1);
        strip.moved(at(190.0), 0.5);
        // The pointer rests before it lets go: no throw.
        assert!(strip.released(1.0, Pace::Full));
        assert_eq!(strip.current(), 1);
        assert_eq!(strip.at(9.0), 1.0);
    }

    #[test]
    fn a_short_swipe_goes_back_and_a_quick_one_goes_on() {
        let mut strip = strip(3);
        strip.pressed(at(600.0), 0.0);
        strip.moved(at(590.0), 0.1);
        strip.moved(at(540.0), 0.5);
        strip.released(1.0, Pace::Full);
        assert_eq!(strip.current(), 0);
        // The same distance, covered in a flick.
        strip.pressed(at(600.0), 2.0);
        strip.moved(at(590.0), 2.0);
        strip.moved(at(540.0), 2.05);
        strip.released(2.06, Pace::Full);
        assert_eq!(strip.current(), 1);
    }

    #[test]
    fn past_the_last_page_the_strip_follows_less_and_comes_back() {
        let mut strip = strip(2);
        strip.jump(1);
        strip.pressed(at(600.0), 0.0);
        strip.moved(at(590.0), 0.1);
        strip.moved(at(290.0), 0.5);
        let pulled = strip.at(0.5) - 1.0;
        assert!(pulled > 0.0 && pulled < 300.0 / WIDTH, "{pulled}");
        strip.released(1.0, Pace::Full);
        assert_eq!(strip.current(), 1);
        assert_eq!(strip.at(9.0), 1.0);
    }

    #[test]
    fn a_swipe_can_catch_the_strip_in_flight() {
        let mut strip = strip(3);
        strip.go_to(2, 0.0, Pace::Full);
        let caught = strip.at(0.1);
        strip.pressed(at(400.0), 0.1);
        strip.moved(at(380.0), 0.1);
        assert!((strip.at(0.1) - caught).abs() < 0.001);
    }

    #[test]
    fn sideways_scrolling_turns_one_page_per_swipe() {
        let mut strip = strip(3);
        assert!(strip.scrolled(120, 0.0, 0, Pace::Full));
        assert_eq!(strip.current(), 1);
        // The scroll coasts on: no second page.
        assert!(!strip.scrolled(120, 0.05, 50, Pace::Full));
        assert!(!strip.scrolled(90, 0.1, 100, Pace::Full));
        assert_eq!(strip.current(), 1);
        // A new swipe, the other way.
        assert!(strip.scrolled(-120, 1.0, 1_000, Pace::Full));
        assert_eq!(strip.current(), 0);
        assert!(!strip.scrolled(-120, 2.0, 2_000, Pace::Full));
    }

    #[test]
    fn steps_stop_at_the_ends_or_go_around() {
        let mut strip = strip(3);
        assert!(!strip.step(-1, false, 0.0, Pace::Reduced));
        assert!(strip.step(-1, true, 0.0, Pace::Reduced));
        assert_eq!(strip.current(), 2);
        assert!(!strip.step(1, false, 0.0, Pace::Reduced));
        assert!(strip.step(1, true, 0.0, Pace::Reduced));
        assert_eq!(strip.current(), 0);
    }

    #[test]
    fn fewer_pages_keep_the_strip_on_a_page_that_exists() {
        let mut strip = strip(4);
        strip.jump(3);
        strip.resize(WIDTH, 2);
        assert_eq!(strip.current(), 1);
        assert_eq!(strip.at(0.0), 1.0);
        strip.resize(360.0, 2);
        assert_eq!(strip.at(0.0), 1.0);
    }
}
