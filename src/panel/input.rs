//! What the user does on the panel, taken from the messages of its window
//! to what stands on it. The controller follows along: it knows whether
//! the pointer is still there, and what a press that nobody claims means.

use super::handler::Core;
use super::keys;
use crate::geometry::Point;
use crate::pages::{Input, Typing, Wheel};
use crate::platform::ime;
use crate::platform::message::{Axis, Button, Compose, PointerEvent, Touch};
use crate::platform::px::{PxPoint, PxRect};
use crate::platform::window::{self, WindowId};

impl Core {
    /// Hands `input` to what stands on the panel. Returns whether it keeps
    /// the press that goes with it for itself.
    pub(super) fn input(&self, input: Input) -> bool {
        self.content().is_some_and(|content| content.input(input))
    }

    /// The pointer did something at this pixel of the window.
    pub(super) fn pointer(&self, window: WindowId, event: PointerEvent, at: PxPoint) {
        if !self.hovered.replace(true) {
            window::tell_when_pointer_leaves(window);
        }
        let taken = self.pointer_input(event, at);
        self.drive(window, |controller, now, desk| {
            controller.pointer(now, desk, event, at, taken)
        });
    }

    fn pointer_input(&self, event: PointerEvent, at: PxPoint) -> bool {
        let Some((spot, on_shell)) = self.spot_on_window(at) else {
            return false;
        };
        match event {
            PointerEvent::Moved => self.input(Input::Move(spot)),
            PointerEvent::Pressed(Button::Primary) if on_shell => {
                let held = self.desk.held();
                self.input(Input::Down {
                    at: spot,
                    shift: held.shift,
                    ctrl: held.ctrl,
                })
            }
            PointerEvent::Released(Button::Primary) => {
                let taken = self.input(Input::Up(spot));
                if !on_shell {
                    // Let go beside the shell: nothing says so once more.
                    self.input(Input::Leave);
                }
                taken
            }
            // The middle button is a click or nothing, which the
            // controller finds out.
            PointerEvent::Pressed(_) | PointerEvent::Released(Button::Middle) => false,
        }
    }

    fn spot_on_window(&self, at: PxPoint) -> Option<(Point, bool)> {
        let now = self.clock.now();
        self.controller.try_borrow().ok()?.spot(now, at)
    }

    /// Whatever touched the panel is gone without a word about its end.
    pub(super) fn touch_left(&self) {
        self.capture_lost();
        self.input(Input::Leave);
    }

    /// The pointer went off the window.
    pub(super) fn pointer_left(&self) {
        self.hovered.set(false);
        let held = self
            .controller
            .try_borrow()
            .is_ok_and(|controller| controller.is_held());
        if !held {
            self.input(Input::Leave);
        }
    }

    /// Windows took the pointer away. Not from a press that is over.
    pub(super) fn capture_lost(&self) {
        let held = self
            .controller
            .try_borrow_mut()
            .is_ok_and(|mut controller| controller.capture_lost());
        if held {
            self.input(Input::Cancel);
        }
    }

    /// A finger or a pen, at this pixel of the desktop. It does what the
    /// main button does, and leaves nothing hovering when it goes.
    pub(super) fn touch(&self, window: WindowId, touch: Touch, at: PxPoint) {
        let Ok(place) = self.controller.try_borrow().map(|c| c.placement()) else {
            return;
        };
        let Some(place) = place else {
            return;
        };
        if let Ok(mut controller) = self.controller.try_borrow_mut() {
            controller.touched(&*self.desk, at);
        }
        let event = match touch {
            Touch::Down => PointerEvent::Pressed(Button::Primary),
            Touch::Moved => PointerEvent::Moved,
            Touch::Up => PointerEvent::Released(Button::Primary),
        };
        let at = place.to_window(at);
        let taken = self.pointer_input(event, at);
        self.drive(window, |controller, now, desk| {
            controller.pointer(now, desk, event, at, taken)
        });
        if touch == Touch::Up {
            self.input(Input::Leave);
        }
    }

    /// The wheel turned with the pointer at this pixel of the desktop.
    pub(super) fn wheel(&self, axis: Axis, delta: i32, at: PxPoint) {
        let Ok(Some(place)) = self.controller.try_borrow().map(|c| c.placement()) else {
            return;
        };
        let (dx, dy) = match axis {
            Axis::Horizontal => (delta, 0),
            Axis::Vertical => (0, delta),
        };
        let at = place.to_stage(place.to_window(at));
        self.input(Input::Wheel(Wheel { at, dx, dy }));
    }

    pub(super) fn key_down(&self, code: u16) {
        if let Some(stroke) = keys::stroke(code, self.desk.held()) {
            self.input(Input::Key(stroke));
        }
    }

    pub(super) fn key_up(&self, code: u16) {
        if let Some(key) = keys::key(code, self.desk.held()) {
            self.input(Input::KeyUp(key));
        }
    }

    pub(super) fn typed(&self, unit: u16) {
        let typed = match self.units.try_borrow_mut() {
            Ok(mut units) => units.take(unit),
            Err(_) => None,
        };
        // Enter, Tab and Backspace came in as keys already.
        if let Some(typed) = typed.filter(|typed| !typed.is_control()) {
            self.input(Input::Text(Typing::Char(typed)));
        }
    }

    /// An input method is at work. Its text goes into the field that has
    /// the keyboard, and its own windows open beside the caret there.
    pub(super) fn composes(&self, window: WindowId, compose: Compose) {
        match compose {
            Compose::Started => {}
            Compose::Changed(0) | Compose::Ended => {
                // What it was done with came in before.
                self.input(Input::Text(Typing::Cancelled));
            }
            Compose::Changed(what) => {
                let composition = ime::read(window, what);
                if composition.result.is_some() {
                    self.input(Input::Text(Typing::Composed(composition.result)));
                }
                if let Some((text, caret)) = composition.shown {
                    self.input(Input::Text(Typing::Composing { text, caret }));
                }
            }
        }
        if let Some(caret) = self.caret() {
            ime::place(window, caret);
        }
    }

    /// The caret in pixels from the corner of the window.
    fn caret(&self) -> Option<PxRect> {
        let caret = self.content()?.caret()?;
        let place = self.controller.try_borrow().ok()?.placement()?;
        let pixels = |dips: f32| (dips * place.scale).round() as i32;
        Some(PxRect::new(
            pixels(caret.left()),
            pixels(caret.top()),
            pixels(caret.right()),
            pixels(caret.bottom()),
        ))
    }
}
