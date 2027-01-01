//! What the pointer does.

use super::{Action, Click, Hold, Interaction, Phase, Pointed, Press, tracks_pointer};
use crate::geometry::Point;
use crate::theme::kit::{CLICK_SLOP, SLIDER_KNOB_ACTIVE};
use crate::ui::{Element, Frame, Id, Role, Value};

impl Interaction {
    pub(super) fn moved(&mut self, frame: &Frame, at: Point, now: f64) -> Action {
        self.pointer = Some(at);
        let Some(press) = self.press.filter(|press| press.hold == Hold::Pointer) else {
            if self.press.is_none() {
                self.hover_to(frame.hit(at).map(|hit| hit.id), now);
            }
            return Action::None;
        };
        let Some(element) = frame.get(press.id).filter(|element| element.is_usable()) else {
            self.press = None;
            return Action::None;
        };
        let over = tracks_pointer(element.role) || element.visible.contains(at);
        self.press = Some(Press { over, ..press });
        track(element, at, Phase::Drag, self.clicks())
    }

    pub(super) fn down(&mut self, frame: &Frame, at: Point, now: f64) -> Action {
        self.pointer = Some(at);
        let hit = frame.hit(at);
        self.hover_to(hit.map(|hit| hit.id), now);
        self.press = None;
        let Some(element) = hit else {
            // A click beside every control takes the keyboard away from
            // the one that had it. What else it means is for the window
            // to say.
            self.set_focus(None, false);
            self.click = None;
            return Action::Unused;
        };
        if !element.is_usable() {
            return Action::None;
        }
        if !element.aside {
            self.set_focus(Some(element.id), false);
        }
        self.count_click(element.id, at, now);
        self.press = Some(Press {
            id: element.id,
            hold: Hold::Pointer,
            over: true,
            start: range_now(element),
        });
        track(element, at, Phase::Down, self.clicks())
    }

    pub(super) fn up(&mut self, frame: &Frame, at: Point, now: f64) -> Action {
        self.pointer = Some(at);
        let press = self.press.take();
        self.hover_to(frame.hit(at).map(|hit| hit.id), now);
        let Some(press) = press.filter(|press| press.hold == Hold::Pointer) else {
            return Action::None;
        };
        let Some(element) = frame.get(press.id).filter(|element| element.is_usable()) else {
            return Action::None;
        };
        if tracks_pointer(element.role) {
            track(element, at, Phase::Up, self.clicks())
        } else if element.visible.contains(at) {
            Action::Activate(element.id)
        } else {
            Action::None
        }
    }

    pub(super) fn left(&mut self) -> Action {
        self.pointer = None;
        if self.press.is_none() {
            self.hover = None;
        }
        Action::None
    }

    /// Counts a press on `id` at `at`: one more than the last when it
    /// follows it soon enough on the same spot, and after a third the
    /// count starts over.
    fn count_click(&mut self, id: Id, at: Point, now: f64) {
        let follows = |last: &Click| {
            let (dx, dy) = (at.x - last.at.x, at.y - last.at.y);
            last.id == id
                && (0.0..=self.double_click()).contains(&(now - last.time))
                && dx.abs() <= CLICK_SLOP
                && dy.abs() <= CLICK_SLOP
        };
        let count = match self.click.filter(follows) {
            Some(last) if last.count < 3 => last.count + 1,
            _ => 1,
        };
        self.click = Some(Click {
            id,
            at,
            time: now,
            count,
        });
    }

    /// Which press in a row on the same place the last one was: 2 for the
    /// second press of a double click. After three it starts over.
    pub fn clicks(&self) -> u8 {
        self.click.map_or(1, |click| click.count)
    }

    /// Lets go of what is held without using it, as when the user takes
    /// something along with it: letting the button go is no click then.
    pub fn let_go(&mut self) {
        self.press = None;
    }

    /// Lets go of what is held without using it. A slider goes back to
    /// where it was grabbed.
    pub(super) fn cancel_press(&mut self, frame: &Frame) -> Action {
        let Some(press) = self.press.take() else {
            return Action::None;
        };
        let under = self.pointer.and_then(|at| frame.hit(at)).map(|hit| hit.id);
        if self.hover != under {
            // The time is not known here; the tooltip simply starts over
            // with the next movement.
            self.hover = under;
        }
        match press.start {
            Some(value) if press.hold == Hold::Pointer => Action::Adjust {
                id: press.id,
                value,
                done: true,
            },
            _ => Action::None,
        }
    }
}

/// What a held pointer at `at` means to an element that follows it.
fn track(element: &Element, at: Point, phase: Phase, clicks: u8) -> Action {
    match element.role {
        Role::Slider => Action::Adjust {
            id: element.id,
            value: slider_value(element, at.x),
            done: phase == Phase::Up,
        },
        Role::TextField | Role::Viewport => Action::Point {
            id: element.id,
            pointed: Pointed { at, phase, clicks },
        },
        _ => Action::None,
    }
}

fn range_now(element: &Element) -> Option<f32> {
    match element.value {
        Value::Range { now, .. } => Some(now),
        _ => None,
    }
}

/// The value of a slider when its knob is dragged to `x`. The knob stays
/// inside the slider, so its centre travels a little less than the width.
pub(super) fn slider_value(element: &Element, x: f32) -> f32 {
    let Value::Range { min, max, step, .. } = element.value else {
        return 0.0;
    };
    let inset = SLIDER_KNOB_ACTIVE / 2.0;
    let travel = (element.rect.width() - 2.0 * inset).max(f32::MIN_POSITIVE);
    let share = ((x - element.rect.left() - inset) / travel).clamp(0.0, 1.0);
    snap_to_step(min + share * (max - min), min, max, step)
}

/// `value` on the nearest step from `min`, and never outside the range.
pub(crate) fn snap_to_step(value: f32, min: f32, max: f32, step: f32) -> f32 {
    let (low, high) = (min.min(max), min.max(max));
    let snapped = if step > 0.0 {
        min + ((value - min) / step).round() * step
    } else {
        value
    };
    if snapped.is_nan() {
        low
    } else {
        snapped.clamp(low, high)
    }
}
