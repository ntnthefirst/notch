//! What the keyboard does.

use super::pointer::snap_to_step;
use super::{Action, Hold, Interaction, Key, Press, focus};
use crate::ui::{Element, Frame, Role, Value};

/// A slider without steps of its own moves by this share of its range for
/// each press of an arrow key.
const KEY_STEPS: f32 = 20.0;

impl Interaction {
    pub(super) fn key_down(&mut self, frame: &Frame, key: Key) -> Action {
        match key {
            Key::Tab | Key::BackTab => {
                let next = focus::next_stop(frame, self.focus, key == Key::Tab);
                self.cancel_press(frame);
                self.set_focus(next, true);
                Action::None
            }
            Key::Escape if self.press.is_some() => self.cancel_press(frame),
            Key::Escape => Action::Unused,
            _ => match self.focus_in(frame) {
                Some(element) => self.key_on(frame, element, key),
                None => Action::Unused,
            },
        }
    }

    pub(super) fn key_up(&mut self, frame: &Frame, key: Key) -> Action {
        let held = self.press.filter(|press| press.hold == Hold::Key);
        match (key, held) {
            (Key::Space, Some(press)) => {
                self.press = None;
                match frame.get(press.id).filter(|element| element.is_usable()) {
                    Some(element) => Action::Activate(element.id),
                    None => Action::None,
                }
            }
            _ => Action::Unused,
        }
    }

    /// A key other than Tab and Escape, with the keyboard on `element`.
    fn key_on(&mut self, frame: &Frame, element: &Element, key: Key) -> Action {
        match (element.role, key) {
            // Every other key in a text field is for its text, and in a
            // viewport for what it shows.
            (Role::TextField | Role::Viewport, _) => Action::Unused,
            (Role::Slider, _) => slider_key(element, key),
            (_, Key::Enter | Key::Space) if element.guarded && !self.ring => Action::Unused,
            (_, Key::Enter) => Action::Activate(element.id),
            (_, Key::Space) => {
                // Held like a mouse button: it acts when it comes up, and
                // Escape before that calls it off.
                self.press = Some(Press {
                    id: element.id,
                    hold: Hold::Key,
                    over: true,
                    start: None,
                });
                Action::None
            }
            _ => self.navigate(frame, element, key),
        }
    }

    /// An arrow key, Home or End on something that is not a slider.
    fn navigate(&mut self, frame: &Frame, element: &Element, key: Key) -> Action {
        let group = focus::roving_parent(frame, element);
        let target = match (group.map(|parent| parent.role), key) {
            (Some(Role::TabList), Key::Left | Key::Right | Key::Home | Key::End)
            | (Some(Role::List), Key::Up | Key::Down | Key::Home | Key::End) => {
                // At the end of a row of tabs or a list the key is used
                // up all the same: it must not jump somewhere else.
                let Some(sibling) = focus::sibling(frame, element, key) else {
                    return Action::None;
                };
                sibling
            }
            (_, Key::Left | Key::Right | Key::Up | Key::Down) => {
                // In a grid first to a tile, also one that is scrolled
                // out of view, and only then to what lies around it.
                let tile = group
                    .filter(|parent| parent.role == Role::Grid)
                    .and_then(|grid| focus::next_tile(frame, element, grid.id, key));
                let neighbour = tile.or_else(|| focus::neighbour(frame, element, key));
                let Some(neighbour) = neighbour else {
                    return Action::Unused;
                };
                neighbour
            }
            _ => return Action::Unused,
        };
        self.set_focus(Some(target), true);
        // In a row of tabs the selection follows the keyboard.
        match group.map(|parent| parent.role) {
            Some(Role::TabList)
                if frame
                    .get(target)
                    .is_some_and(|tab| tab.parent == element.parent) =>
            {
                Action::Activate(target)
            }
            _ => Action::None,
        }
    }
}

/// An arrow key, Home or End on a slider.
fn slider_key(element: &Element, key: Key) -> Action {
    let Value::Range {
        now,
        min,
        max,
        step,
    } = element.value
    else {
        return Action::Unused;
    };
    let stride = stride(min, max, step);
    let value = match key {
        Key::Left | Key::Down => now - stride,
        Key::Right | Key::Up => now + stride,
        Key::Home => min,
        Key::End => max,
        _ => return Action::Unused,
    };
    Action::Adjust {
        id: element.id,
        value: snap_to_step(value, min, max, step),
        done: true,
    }
}

/// How far one press of an arrow key moves a slider.
pub(crate) fn stride(min: f32, max: f32, step: f32) -> f32 {
    if step > 0.0 {
        step
    } else {
        (max - min) / KEY_STEPS
    }
}
