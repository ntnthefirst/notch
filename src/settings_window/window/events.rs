//! The messages of the window.

use std::cell::RefMut;

use super::{Area, FRAME, Inner, State, keys, reader};
use crate::geometry::Point;
use crate::pages::input::Wheel;
use crate::pages::{Input, Typing};
use crate::platform::app_window::{self as calls, Event, Handler, Part, Pointer};
use crate::platform::px::PxPoint;
use crate::platform::window::{self, WindowId};
use crate::settings::shortcut::Modifiers;
use crate::settings_window::title_bar;
use crate::theme::settings_window::MIN_SIZE;

impl Handler for Inner {
    fn event(&self, id: WindowId, event: Event) -> Option<isize> {
        if self.closed.get() {
            return None;
        }
        match event {
            Event::Paint => self.paint(id),
            Event::Erase(ground) => {
                calls::wipe(id, ground, self.palette(self.colours()).shell);
                return Some(1);
            }
            Event::Resized { .. } => self.resized(id),
            Event::Rescaled { place, .. } => {
                // As many pixels can hold another scale.
                if let Some(mut state) = self.state() {
                    state.surface = None;
                }
                calls::move_to(id, place);
                self.resized(id);
            }
            Event::Pointer(what, at) => self.pointer(id, what, at, Area::Inside),
            Event::OnBar(what, at) => {
                self.pointer(id, what, calls::to_inside(id, at), Area::Bar);
                // Windows goes on with a move: it shows the layouts to
                // snap to. A press it would draw a button of its own for.
                return (what != Pointer::Moved).then_some(0);
            }
            Event::PointerLeft => self.left(id, Area::Inside),
            Event::BarLeft => self.left(id, Area::Bar),
            Event::Active(active) => {
                self.active.set(active);
                self.invalidate(id);
                return None;
            }
            Event::CaptureLost => {}
            Event::Wheel { dx, dy, at } => {
                let at = dips(id, calls::to_inside(id, at));
                self.input(id, Input::Wheel(Wheel { at, dx, dy }));
            }
            Event::Key { down, code, system } => return self.key(id, down, code, system),
            Event::Char { unit, system } => return self.typed(id, unit, system),
            Event::FocusLost => self.input(id, Input::Blur),
            Event::Timer(FRAME) => {
                window::stop_timer(id, FRAME);
                self.invalidate(id);
            }
            Event::Timer(_) => return None,
            Event::SettingsChanged => {
                self.frame(id, &self.palette(self.colours()));
                self.invalidate(id);
            }
            Event::Object { wparam, lparam } => return self.object(id, wparam, lparam),
            Event::App(reader::WAKE) => self.asked(id),
            Event::App(_) => return None,
            Event::Close => self.close(id),
        }
        Some(0)
    }

    fn part(&self, id: WindowId, at: PxPoint) -> Part {
        let maximized = calls::is_maximized(id);
        title_bar::part(at, calls::inside(id), Self::scale(id), maximized)
    }

    fn smallest(&self, id: WindowId) -> Option<(i32, i32)> {
        let scale = Self::scale(id);
        let frame = calls::frame(id);
        Some((
            (MIN_SIZE.width * scale) as i32 + frame.width,
            (MIN_SIZE.height * scale) as i32 + frame.height,
        ))
    }
}

/// A pixel of the inside of the window in DIPs.
fn dips(id: WindowId, at: PxPoint) -> Point {
    let scale = Inner::scale(id);
    Point::new(at.x as f32 / scale, at.y as f32 / scale)
}

impl Inner {
    fn state(&self) -> Option<RefMut<'_, State>> {
        self.state.try_borrow_mut().ok()
    }

    fn paint(&self, id: WindowId) {
        let due = self
            .state()
            .is_some_and(|state| state.stale || state.surface.is_none());
        // A frame that cannot be drawn leaves the last one standing.
        if due && self.render(id).is_ok() {
            self.tell(id);
        }
        let state = self.state();
        calls::paint(id, state.as_ref().and_then(|state| state.surface.as_ref()));
    }

    /// Draws the window again before it shows in its new size, so that no
    /// strip of it is ever empty.
    fn resized(&self, id: WindowId) {
        calls::extend_top(id);
        self.invalidate(id);
        calls::update(id);
    }

    /// The pointer left `area`. It may be in the other one by now.
    fn left(&self, id: WindowId, area: Area) {
        let gone = self.state().is_some_and(|mut state| {
            let gone = state.watched == Some(area);
            if gone {
                state.watched = None;
            }
            gone
        });
        if gone {
            self.input(id, Input::Leave);
        }
    }

    fn pointer(&self, id: WindowId, what: Pointer, at: PxPoint, area: Area) {
        let at = dips(id, at);
        let input = match what {
            Pointer::Moved => {
                let entered = self
                    .state()
                    .is_some_and(|mut state| state.watched.replace(area) != Some(area));
                if entered {
                    calls::watch_leave(id, area == Area::Bar);
                }
                Input::Move(at)
            }
            Pointer::Pressed => {
                window::capture_pointer(id);
                let [ctrl, _, shift, _] = calls::held();
                Input::Down { at, shift, ctrl }
            }
            Pointer::Released => {
                window::release_pointer();
                Input::Up(at)
            }
        };
        self.input(id, input);
    }

    fn key(&self, id: WindowId, down: bool, code: u16, system: bool) -> Option<isize> {
        let [ctrl, alt, shift, win] = calls::held();
        if down && self.state()?.screen.is_recording() {
            let model = self.delegate.model();
            let modifiers = Modifiers {
                ctrl,
                alt,
                shift,
                win,
            };
            let effects = self.state()?.screen.record_key(code, modifiers, &model);
            self.perform(id, effects);
            self.invalidate(id);
            return Some(0);
        }
        // Windows keeps its own keys with Alt, such as Alt+F4.
        if system {
            return None;
        }
        let stroke = keys::stroke(code, shift, ctrl)?;
        let input = if down {
            Input::Key(stroke)
        } else {
            Input::KeyUp(stroke.key)
        };
        self.input(id, input);
        Some(0)
    }

    fn typed(&self, id: WindowId, unit: u16, system: bool) -> Option<isize> {
        let (character, recording) = {
            let mut state = self.state()?;
            (state.units.take(unit), state.screen.is_recording())
        };
        if recording {
            return Some(0);
        }
        if system {
            return None;
        }
        if let Some(character) = character {
            self.input(id, Input::Text(Typing::Char(character)));
        }
        Some(0)
    }
}
