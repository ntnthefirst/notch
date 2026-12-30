//! Pointer and keyboard on a frame: what is under the pointer, what is held
//! down, what has the keyboard, and what all that asks of the page.
//!
//! Nothing here knows about windows or messages. The window hands in
//! [`Event`]s, each with the frame that is on screen, and gets back an
//! [`Action`] for the page to carry out. The same events on the same frames
//! always give the same result, so every rule is tested without a window.

mod focus;
mod keys;
mod pointer;

#[cfg(test)]
mod tests;

// A screen reader sets a value by the same rules as the pointer and the
// keys, and the audit follows the Tab key.
#[cfg(any(test, feature = "dev"))]
pub(crate) use focus::is_stop;
pub(crate) use keys::stride;
pub(crate) use pointer::snap_to_step;

use super::{Frame, Id, Role};
use crate::geometry::Point;
use crate::theme::kit::{DOUBLE_CLICK, TOOLTIP_DELAY};

/// The keys that move through a page and use its controls, and the ones
/// a text field acts on. The characters that are typed are not among
/// them: those go to the editor of the field that has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Tab,
    /// Tab with Shift.
    BackTab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Enter,
    Space,
    Escape,
    Backspace,
    Delete,
    /// The letters that are a shortcut in a text field when Ctrl is held.
    A,
    C,
    V,
    X,
    Y,
    Z,
    /// A key of the number row or the number pad, from 1 to 9, whatever
    /// the layout prints on it.
    Digit(u8),
}

/// Something the user did, in DIPs from the top-left corner of the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Move(Point),
    /// The main button went down.
    Down(Point),
    Up(Point),
    /// The pointer left the panel.
    Leave,
    KeyDown(Key),
    KeyUp(Key),
    /// The panel lost the keyboard.
    Blur,
}

/// Which part of a press a [`Action::Point`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Drag,
    Up,
}

/// What the pointer did on a text field or a viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointed {
    pub at: Point,
    pub phase: Phase,
    /// Which press in a row on the same place this is: 1 for a click, 2
    /// for the second press of a double click, 3 for the third. After
    /// three it starts over.
    pub clicks: u8,
}

/// What an event asks of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// The event was dealt with here: nothing for the page to do.
    None,
    /// The event means nothing to the frame. The window may give it a
    /// meaning of its own: an arrow key that switches pages, Escape that
    /// closes the panel, a key for the text field that has the keyboard,
    /// a press beside every control.
    Unused,
    /// A button was clicked, a switch flipped, a tab or a row chosen.
    Activate(Id),
    /// A slider was moved to `value`. `done` is false while it is being
    /// dragged and true for the value it is let go at.
    Adjust { id: Id, value: f32, done: bool },
    /// The pointer went down on a text field, moved while held, or was let
    /// go. The page hands it to the editor of that field with
    /// [`Kit::point_text`](super::Kit::point_text). On a viewport the page
    /// moves what it shows along.
    Point { id: Id, pointed: Pointed },
}

/// How the pointer and the keyboard stand to one element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointing {
    pub hovered: bool,
    pub pressed: bool,
    /// It has the keyboard.
    pub focused: bool,
    /// It has the keyboard and got it from the keyboard, so the focus
    /// ring shows.
    pub ring: bool,
}

/// What holds an element down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hold {
    Pointer,
    /// The space bar.
    Key,
}

/// The last time the main button went down on an element.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Click {
    id: Id,
    at: Point,
    time: f64,
    count: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    id: Id,
    hold: Hold,
    /// Whether the pointer is still on the element. A button dragged off
    /// comes up again and is not clicked when let go there.
    over: bool,
    /// The value a slider had when it was grabbed, for Escape to bring
    /// back.
    start: Option<f32>,
}

/// The state of pointer and keyboard between events.
#[derive(Clone, Debug, Default)]
pub struct Interaction {
    pointer: Option<Point>,
    hover: Option<Id>,
    /// When the pointer came onto the hovered element.
    hover_since: f64,
    press: Option<Press>,
    click: Option<Click>,
    /// The longest time between the presses of a double click, when
    /// Windows has said what the user chose.
    double_click: Option<f32>,
    focus: Option<Id>,
    /// Whether focus was last moved with the keyboard.
    ring: bool,
    /// States forced on elements, so one image can show them side by side.
    #[cfg(feature = "dev")]
    poses: Vec<(Id, Pointing)>,
}

impl Interaction {
    /// Takes in one event. `frame` is the frame on screen, `now` the time
    /// in seconds on the clock the frames are drawn by.
    pub fn handle(&mut self, frame: &Frame, event: Event, now: f64) -> Action {
        match event {
            Event::Move(at) => self.moved(frame, at, now),
            Event::Down(at) => self.down(frame, at, now),
            Event::Up(at) => self.up(frame, at, now),
            Event::Leave => self.left(),
            Event::KeyDown(key) => self.key_down(frame, key),
            Event::KeyUp(key) => self.key_up(frame, key),
            Event::Blur => self.blur(frame),
        }
    }

    /// How pointer and keyboard stand to the element `id`.
    pub fn pointing(&self, id: Id) -> Pointing {
        #[cfg(feature = "dev")]
        if let Some((_, pose)) = self.poses.iter().find(|(posed, _)| *posed == id) {
            return *pose;
        }
        let held = self.press.filter(|press| press.id == id);
        let focused = self.focus == Some(id);
        Pointing {
            // While something is held, nothing else reacts to the pointer.
            hovered: self.hover == Some(id) && self.press.is_none_or(|press| press.id == id),
            pressed: held.is_some_and(|press| press.over),
            focused,
            ring: focused && self.ring,
        }
    }

    pub fn hovered(&self) -> Option<Id> {
        self.hover
    }

    pub fn pressed(&self) -> Option<Id> {
        self.press.map(|press| press.id)
    }

    /// The element that has the keyboard.
    pub fn focused(&self) -> Option<Id> {
        self.focus
    }

    /// Gives the keyboard to `id`, or to nothing. With `ring` the focus
    /// ring shows, as after the Tab key.
    pub fn set_focus(&mut self, id: Option<Id>, ring: bool) {
        self.focus = id;
        self.ring = ring && id.is_some();
    }

    /// Brings the state in line with a new frame: what is gone or can no
    /// longer be used is let go of, and the pointer, though it did not
    /// move, may now be on something else.
    pub fn reconcile(&mut self, frame: &Frame, now: f64) {
        let usable = |id: Id| frame.get(id).is_some_and(|element| element.is_usable());
        if self.press.is_some_and(|press| !usable(press.id)) {
            self.press = None;
        }
        if self.focus.is_some_and(|id| !usable(id)) {
            self.set_focus(None, false);
        }
        if self.press.is_none() {
            let under = self.pointer.and_then(|at| frame.hit(at)).map(|hit| hit.id);
            self.hover_to(under, now);
        }
    }

    /// Forgets everything the user did, as when the panel hides.
    pub fn reset(&mut self) {
        *self = Self {
            double_click: self.double_click,
            ..Self::default()
        };
    }

    /// Takes over the longest time between the presses of a double click
    /// that the user set in Windows, in seconds.
    pub fn set_double_click(&mut self, seconds: f32) {
        self.double_click = Some(seconds);
    }

    fn double_click(&self) -> f64 {
        f64::from(self.double_click.unwrap_or(DOUBLE_CLICK))
    }

    /// The element whose tooltip shows at `now`: the one the pointer has
    /// rested on long enough, or the one the keyboard moved to. Only
    /// elements with a detail have a tooltip.
    pub fn tooltip(&self, frame: &Frame, now: f64) -> Option<Id> {
        if self.press.is_some() {
            return None;
        }
        let explained = |id: Id| {
            frame
                .get(id)
                .is_some_and(|element| !frame.detail(element).is_empty())
        };
        let by_keyboard = self.focus.filter(|id| self.ring && explained(*id));
        let by_pointer = self
            .hover
            .filter(|id| explained(*id) && now >= self.tooltip_time());
        by_keyboard.or(by_pointer)
    }

    /// When a tooltip is waiting for the pointer to have rested long
    /// enough: the moment it is due. The window draws a frame then; until
    /// then nothing needs to tick.
    pub fn wake_at(&self, frame: &Frame, now: f64) -> Option<f64> {
        let waiting = self.press.is_none()
            && now < self.tooltip_time()
            && self
                .hover
                .and_then(|id| frame.get(id))
                .is_some_and(|element| !frame.detail(element).is_empty());
        waiting.then(|| self.tooltip_time())
    }

    fn tooltip_time(&self) -> f64 {
        self.hover_since + f64::from(TOOLTIP_DELAY)
    }

    fn hover_to(&mut self, id: Option<Id>, now: f64) {
        if self.hover != id {
            self.hover = id;
            self.hover_since = now;
        }
    }

    /// The focused element, when it is there and can be used.
    fn focus_in<'a>(&self, frame: &'a Frame) -> Option<&'a super::Element> {
        self.focus
            .and_then(|id| frame.get(id))
            .filter(|element| element.is_usable())
    }

    fn blur(&mut self, frame: &Frame) -> Action {
        self.ring = false;
        // A slider that was being dragged goes back: the drag never ended.
        self.cancel_press(frame)
    }

    /// Forces a state on an element, whatever pointer and keyboard do.
    #[cfg(feature = "dev")]
    pub fn pose(&mut self, id: Id, pose: Pointing) {
        self.poses.retain(|(posed, _)| *posed != id);
        self.poses.push((id, pose));
    }
}

/// Whether elements of `role` follow the pointer while it is held down on
/// them, also outside their own rectangle.
const fn tracks_pointer(role: Role) -> bool {
    matches!(role, Role::Slider | Role::TextField | Role::Viewport)
}
