//! The messages of the window.

use std::cell::RefMut;

use super::{FRAME, Inner, State, keys, reader};
use crate::geometry::Point;
use crate::pages::input::Wheel;
use crate::pages::{Input, Typing};
use crate::platform::app_window::{self as calls, Event, Handler, Pointer};
use crate::platform::px::PxPoint;
use crate::platform::window::{self, WindowId};
use crate::settings::shortcut::Modifiers;
use crate::theme::settings_window::MIN_SIZE;

impl Handler for Inner {
    fn event(&self, id: WindowId, event: Event) -> Option<isize> {
        if self.closed.get() {
            return None;
        }
        match event {
            Event::Paint => self.paint(id),
            Event::Erase => return Some(1),
            Event::Resized { .. } => self.invalidate(id),
            Event::Rescaled { place, .. } => {
                calls::move_to(id, place);
                self.invalidate(id);
            }
            Event::Pointer(what, at) => self.pointer(id, what, at),
            Event::PointerLeft => {
                self.state()?.watched = false;
                self.input(id, Input::Leave);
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
                calls::set_dark_title(id, !super::apps_use_light_theme());
                self.invalidate(id);
            }
            Event::Object { wparam, lparam } => return self.object(id, wparam, lparam),
            Event::App(reader::WAKE) => self.asked(id),
            Event::App(_) => return None,
            Event::Close => self.close(id),
        }
        Some(0)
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

    fn pointer(&self, id: WindowId, what: Pointer, at: PxPoint) {
        let at = dips(id, at);
        let input = match what {
            Pointer::Moved => {
                let first = self
                    .state()
                    .is_some_and(|mut state| !std::mem::replace(&mut state.watched, true));
                if first {
                    calls::watch_leave(id);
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
