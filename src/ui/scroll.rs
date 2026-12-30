//! Where scrolled content is: the model behind a scroll area.
//!
//! The window hands in what the user did, a turn of the wheel or a
//! movement of two fingers, and asks where the content is at a moment.
//! Like everything in [`crate::motion`] the answer is a function of time:
//! nothing here ticks.

use crate::motion::drag::stretch;
use crate::motion::{Animated, Inertia, Pace};
use crate::theme::kit::{SCROLL_FADE, SCROLL_IDLE, WHEEL_NOTCH};
use crate::theme::motion::{FOLLOW, SCROLL_RETURN};

/// Content comes to rest on a whole DIP, so text in it stays sharp.
const REST_GRID: f32 = 1.0;

/// Fingers moving the content.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pan {
    /// Where the fingers ask the content to be, also past its ends.
    wanted: f32,
    /// When they last moved.
    last: f64,
}

/// How far content is scrolled, in DIPs from its start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scroll {
    /// Where the content is, or is going on a spring.
    place: Animated,
    /// A coast after the fingers let go at speed.
    coast: Option<Inertia>,
    pan: Option<Pan>,
    /// The furthest it scrolls: what the content is longer than its view.
    limit: f32,
    view: f32,
    /// Length over which it fades out at an edge that hides more.
    fade: f32,
}

impl Default for Scroll {
    fn default() -> Self {
        Self {
            place: Animated::new(0.0),
            coast: None,
            pan: None,
            limit: 0.0,
            view: 0.0,
            fade: SCROLL_FADE,
        }
    }
}

impl Scroll {
    /// The same with another length of fading, for a short list whose
    /// first and last row have to stay readable.
    #[must_use]
    pub const fn fading(self, fade: f32) -> Self {
        Self { fade, ..self }
    }

    pub(super) const fn fade(&self) -> f32 {
        self.fade
    }

    /// How far the content is scrolled at `now`. Below zero or beyond
    /// [`Scroll::limit`] while it is pulled past an end.
    pub fn offset(&self, now: f64) -> f32 {
        match (self.pan, self.coast) {
            (Some(pan), _) => self.resist(pan.wanted),
            (None, Some(coast)) => coast.sample(now).value,
            (None, None) => self.place.sample(now).value,
        }
    }

    /// The furthest the content scrolls.
    pub fn limit(&self) -> f32 {
        self.limit
    }

    /// Whether the content stays where it is until the user moves it.
    pub fn is_settled(&self, now: f64) -> bool {
        self.pan.is_none()
            && self.coast.is_none_or(|coast| coast.is_settled(now))
            && self.place.is_settled(now)
    }

    /// While fingers rest on the touchpad nothing moves, but when they
    /// have been still this long the movement counts as over: the moment
    /// to look again.
    pub fn wake_at(&self) -> Option<f64> {
        self.pan.map(|pan| pan.last + f64::from(SCROLL_IDLE))
    }

    /// Tells how long the content is and how much of it shows. Content
    /// that got shorter is brought back into view.
    pub fn set_extent(&mut self, content: f32, view: f32, now: f64, pace: Pace) {
        let whole = |length: f32| {
            if length.is_finite() {
                length.max(0.0)
            } else {
                0.0
            }
        };
        self.view = whole(view);
        self.limit = (whole(content) - self.view).max(0.0);
        let free = self.pan.is_none() && self.coast.is_none();
        if free && self.place.target() > self.limit {
            self.place.retarget(now, self.limit, SCROLL_RETURN, pace);
        }
    }

    /// The wheel turned `notches` notches; positive is further into the
    /// content. Turns that follow quickly add up.
    pub fn wheel(&mut self, notches: f32, now: f64, pace: Pace) {
        self.take_over(now);
        let from = self.place.target().clamp(0.0, self.limit);
        let target = (from + notches * WHEEL_NOTCH).clamp(0.0, self.limit);
        self.place.retarget(now, target, FOLLOW, pace);
    }

    /// Fingers moved the content `delta` DIPs further. It follows them
    /// exactly, and with growing reluctance past an end.
    pub fn pan(&mut self, delta: f32, now: f64) {
        let wanted = match self.pan {
            Some(pan) => pan.wanted,
            None => self.offset(now),
        };
        let delta = if delta.is_finite() { delta } else { 0.0 };
        self.coast = None;
        self.pan = Some(Pan {
            wanted: wanted + delta,
            last: now,
        });
        self.place.set(self.resist(wanted + delta));
    }

    /// The fingers let go, moving at `velocity` DIPs per second. The
    /// content coasts on and slows down; past an end it comes back.
    pub fn release(&mut self, velocity: f32, now: f64, pace: Pace) {
        let at = self.offset(now);
        self.pan = None;
        self.coast = None;
        self.place.set(at);
        let inside = (0.0..=self.limit).contains(&at);
        if !inside {
            let end = at.clamp(0.0, self.limit);
            self.place.launch(now, velocity, end, SCROLL_RETURN, pace);
        } else if pace == Pace::Full {
            self.coast = Some(Inertia::release(now, at, velocity, REST_GRID, pace));
        }
    }

    /// Looks after what ends by itself, at `now`: fingers that stopped
    /// moving have let go, and a coast that runs past an end turns back.
    /// A scroll area does this before every frame it draws.
    pub fn settle(&mut self, now: f64, pace: Pace) {
        if self
            .pan
            .is_some_and(|pan| now - pan.last >= f64::from(SCROLL_IDLE))
        {
            self.release(0.0, now, pace);
        }
        let Some(coast) = self.coast else {
            return;
        };
        let sample = coast.sample(now);
        let inside = (0.0..=self.limit).contains(&sample.value);
        if coast.is_settled(now) || !inside {
            self.coast = None;
            self.place.set(sample.value);
            let end = sample.value.clamp(0.0, self.limit);
            if end != sample.value {
                self.place
                    .launch(now, sample.velocity, end, SCROLL_RETURN, pace);
            }
        }
    }

    /// Scrolls no further than needed to show the stretch from `top` to
    /// `bottom` of the content: the row the keyboard moved to.
    pub fn reveal(&mut self, top: f32, bottom: f32, now: f64, pace: Pace) {
        let from = self.place.target();
        let target = if top < from {
            top
        } else if bottom > from + self.view {
            bottom - self.view
        } else {
            return;
        };
        self.take_over(now);
        let target = target.clamp(0.0, self.limit);
        self.place.retarget(now, target, FOLLOW, pace);
    }

    /// Ends a pan or a coast where it is, so a spring can go on from
    /// there.
    fn take_over(&mut self, now: f64) {
        if self.pan.is_some() || self.coast.is_some() {
            let at = self.offset(now);
            self.pan = None;
            self.coast = None;
            self.place.set(at);
        }
    }

    /// Where the content shows when the fingers ask for `wanted`: the
    /// same inside its ends, and held back beyond them.
    fn resist(&self, wanted: f32) -> f32 {
        if self.view <= 0.0 {
            wanted.clamp(0.0, self.limit)
        } else if wanted < 0.0 {
            -stretch(-wanted, self.view)
        } else if wanted > self.limit {
            self.limit + stretch(wanted - self.limit, self.view)
        } else {
            wanted
        }
    }
}

#[cfg(test)]
mod tests;
