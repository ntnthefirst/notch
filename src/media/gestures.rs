//! Gestures on the small notch while it shows music: a sideways swipe
//! changes track, scrolling changes the volume, a middle click mutes.
//!
//! Pure mapping from input to intent. The host feeds in what the pointer
//! and the wheel did, with the time, and carries out the [`Action`]s.

use crate::theme::media as tuning;

#[cfg(test)]
mod tests;

/// What a gesture on the small notch asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    NextTrack,
    PreviousTrack,
    /// Change the volume by this much, where 1 is the whole range. Always
    /// a whole number of percents.
    Volume(f32),
    ToggleMute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

/// The volume after a change: inside the range and on a whole percent.
pub fn nudged_volume(volume: f32, change: f32) -> f32 {
    let target = volume + change;
    if target.is_nan() {
        return 0.0;
    }
    let grains = (target.clamp(0.0, 1.0) / tuning::VOLUME_GRAIN).round();
    (grains * tuning::VOLUME_GRAIN).min(1.0)
}

/// The gestures of the small notch, across the events that make them up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gestures {
    drag: Drag,
    sideways: Sideways,
    volume: VolumeScroll,
}

impl Gestures {
    pub fn new() -> Self {
        Self::default()
    }

    /// A click that was not a drag. Only the middle button means
    /// something for the music.
    pub const fn clicked(&self, button: Button) -> Option<Action> {
        match button {
            Button::Middle => Some(Action::ToggleMute),
            Button::Left | Button::Right => None,
        }
    }

    /// The pointer went down on the small notch.
    pub fn drag_started(&mut self) {
        self.drag = Drag::default();
    }

    /// The pointer moved while down. `dx` and `dy` are how far it is from
    /// where it went down, in DIPs; right and down are positive. A swipe
    /// to the left is the next track, as when turning a page.
    pub fn dragged(&mut self, dx: f32, dy: f32) -> Option<Action> {
        self.drag.moved(dx, dy)
    }

    /// The pointer went up, or the drag was taken away.
    pub fn drag_ended(&mut self) {
        self.drag = Drag::default();
    }

    /// The wheel turned sideways, or two fingers moved sideways on a
    /// touchpad. `delta` is in wheel units as Windows reports them:
    /// positive to the right, which is the next track.
    pub fn scrolled_sideways(&mut self, delta: i32, now_ms: u64) -> Option<Action> {
        self.sideways.scrolled(delta, now_ms)
    }

    /// The wheel turned. `delta` is in wheel units as Windows reports
    /// them: positive away from the user, which is louder.
    pub fn scrolled(&mut self, delta: i32, now_ms: u64) -> Option<Action> {
        self.volume.scrolled(delta, now_ms)
    }
}

/// A press that may become a swipe. It changes track once at most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Drag {
    /// The drag changed track already, or turned out to be something
    /// else, such as tucking the notch away.
    spent: bool,
}

impl Drag {
    fn moved(&mut self, dx: f32, dy: f32) -> Option<Action> {
        if self.spent || !dx.is_finite() || !dy.is_finite() {
            return None;
        }
        let (across, along) = (dx.abs(), dy.abs());
        if along >= tuning::SWIPE_DISTANCE && along > across {
            self.spent = true;
            return None;
        }
        let swipe = across >= tuning::SWIPE_DISTANCE && across >= along * tuning::SWIPE_DOMINANCE;
        if !swipe {
            return None;
        }
        self.spent = true;
        Some(if dx < 0.0 {
            Action::NextTrack
        } else {
            Action::PreviousTrack
        })
    }
}

/// Sideways scrolling that may become a swipe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sideways {
    /// Scrolling collected in this swipe, in wheel units.
    travelled: i32,
    /// The way this swipe changed track: 1, -1, or 0 if it has not yet.
    fired: i32,
    last_ms: Option<u64>,
}

impl Sideways {
    fn scrolled(&mut self, delta: i32, now_ms: u64) -> Option<Action> {
        let pause = self.last_ms.map(|at| now_ms.saturating_sub(at));
        let fresh = pause.is_none_or(|pause| pause > tuning::SWIPE_WHEEL_GAP_MS);
        // A coasting scroll never turns around: movement the other way
        // is the user's hand again.
        let turned = self.fired != 0 && delta.signum() == -self.fired;
        if fresh || turned {
            self.travelled = 0;
            self.fired = 0;
        }
        self.last_ms = Some(now_ms);
        if self.fired != 0 {
            return None;
        }
        self.travelled = self.travelled.saturating_add(delta);
        if self.travelled.unsigned_abs() < tuning::SWIPE_WHEEL_DISTANCE.unsigned_abs() {
            return None;
        }
        self.fired = self.travelled.signum();
        self.travelled = 0;
        Some(if self.fired > 0 {
            Action::NextTrack
        } else {
            Action::PreviousTrack
        })
    }
}

/// Wheel movement turned into volume changes. A calm turn moves in small
/// steps; a fast one covers the range in a few flicks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct VolumeScroll {
    /// 1 for louder, -1 for softer, 0 before the first turn.
    direction: i32,
    /// How fast the wheel turns, in notches per second, smoothed.
    pace: f32,
    /// Change that was not handed out yet, in grains: less than one.
    carry: f32,
    last_ms: Option<u64>,
}

impl VolumeScroll {
    fn scrolled(&mut self, delta: i32, now_ms: u64) -> Option<Action> {
        if delta == 0 {
            return None;
        }
        let direction = delta.signum();
        let notches = delta.unsigned_abs() as f32 / tuning::WHEEL_NOTCH as f32;
        let pause = self.last_ms.map(|at| now_ms.saturating_sub(at));
        self.last_ms = Some(now_ms);
        match pause {
            Some(pause) if direction == self.direction && pause <= tuning::VOLUME_SCROLL_GAP_MS => {
                let seconds = pause.max(tuning::VOLUME_SCROLL_INTERVAL_MIN_MS) as f32 / 1_000.0;
                self.pace = (self.pace + notches / seconds) / 2.0;
            }
            _ => {
                self.direction = direction;
                self.pace = 0.0;
                self.carry = 0.0;
            }
        }
        let grains_per_notch = tuning::VOLUME_STEP / tuning::VOLUME_GRAIN * self.boost();
        self.carry += direction as f32 * notches * grains_per_notch;
        let grains = self.carry.trunc();
        if grains == 0.0 {
            return None;
        }
        self.carry -= grains;
        Some(Action::Volume(grains * tuning::VOLUME_GRAIN))
    }

    /// How many times a notch counts at the current pace.
    fn boost(&self) -> f32 {
        let span = tuning::VOLUME_BOOST_FULL - tuning::VOLUME_BOOST_FROM;
        let above = ((self.pace - tuning::VOLUME_BOOST_FROM) / span).clamp(0.0, 1.0);
        1.0 + (tuning::VOLUME_BOOST_MAX - 1.0) * above
    }
}
