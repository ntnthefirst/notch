//! What the window hands to the host, and what of it reaches a page.

use super::context::Context;
use super::typing::Typing;
use crate::geometry::Point;
use crate::theme::media::WHEEL_NOTCH;
use crate::ui::{Key, Scroll, Stroke};

/// Something the user did, in DIPs from the top-left corner of the
/// panel. The window translates its messages into these and hands them
/// to [`Host::input`](super::Host::input).
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Move(Point),
    /// The main button went down, with Shift or Ctrl held or not.
    Down {
        at: Point,
        shift: bool,
        ctrl: bool,
    },
    Up(Point),
    /// The pointer left the panel.
    Leave,
    /// Windows took the pointer away while the button was down: the press
    /// never ends, and nothing comes of it.
    Cancel,
    /// The middle button was clicked.
    MiddleClick(Point),
    Wheel(Wheel),
    /// A key went down, with what was held down with it.
    Key(Stroke),
    KeyUp(Key),
    /// Text on its way into the field that has the keyboard.
    Text(Typing),
    /// The panel lost the keyboard.
    Blur,
}

/// The wheel turned, or two fingers moved on a touchpad, in the units of
/// Windows: 120 for one notch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub at: Point,
    /// Positive to the right.
    pub dx: i32,
    /// Positive away from the user.
    pub dy: i32,
}

impl Wheel {
    /// Whether it went more sideways than up or down.
    pub const fn is_sideways(&self) -> bool {
        self.dx.unsigned_abs() > self.dy.unsigned_abs()
    }

    /// Moves the content of `scroll` along when the wheel went up or
    /// down. Returns whether there is anything to scroll, which is the
    /// answer of a page to [`Loose::Wheel`].
    pub fn scroll(&self, scroll: &mut Scroll, cx: &Context<'_>) -> bool {
        if self.dy == 0 || self.is_sideways() || scroll.limit() <= 0.0 {
            return false;
        }
        let notches = -self.dy as f32 / WHEEL_NOTCH as f32;
        scroll.wheel(notches, cx.env.now, cx.env.pace);
        true
    }
}

/// What reaches a page when no element of the kit took it.
#[derive(Clone, Debug, PartialEq)]
pub enum Loose {
    /// A key. With the keyboard on a text field of the page this is every
    /// key but Tab: hand it to [`Reply::type_key`](super::Reply::type_key).
    Key(Stroke),
    /// Text for the field that has the keyboard: hand it to the editor
    /// behind that field with [`Typing::enter`].
    Text(Typing),
    /// The wheel over the page. A page takes what moves something on it;
    /// what it leaves turns the page when it went sideways.
    Wheel(Wheel),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::date::{Date, Time};
    use crate::motion::Pace;
    use crate::pages::{Models, Wall};
    use crate::strings::Lang;
    use crate::ui::Env;

    fn context() -> Context<'static> {
        let noon = Time::new(12, 0, 0).unwrap();
        Context {
            env: Env {
                pace: Pace::Reduced,
                ..Env::dark(1.0, 5.0)
            },
            lang: Lang::Nl,
            regional: Default::default(),
            wall: Wall {
                unix_ms: 5_000,
                local: Date::new(2026, 11, 10).unwrap().at(noon),
            },
            models: Models::default(),
        }
    }

    const fn wheel(dx: i32, dy: i32) -> Wheel {
        let at = Point::new(0.0, 0.0);
        Wheel { at, dx, dy }
    }

    #[test]
    fn the_wheel_scrolls_what_is_longer_than_its_room() {
        let cx = context();
        let mut scroll = Scroll::default();
        assert!(!wheel(0, -WHEEL_NOTCH).scroll(&mut scroll, &cx));
        scroll.set_extent(500.0, 100.0, cx.env.now, cx.env.pace);
        assert!(wheel(0, -WHEEL_NOTCH).scroll(&mut scroll, &cx));
        assert!(scroll.offset(cx.env.now) > 0.0);
        assert!(wheel(0, 2 * WHEEL_NOTCH).scroll(&mut scroll, &cx));
        assert_eq!(scroll.offset(cx.env.now), 0.0);
    }

    #[test]
    fn sideways_movement_is_left_for_the_strip_of_pages() {
        let cx = context();
        let mut scroll = Scroll::default();
        scroll.set_extent(500.0, 100.0, cx.env.now, cx.env.pace);
        assert!(!wheel(WHEEL_NOTCH, 10).scroll(&mut scroll, &cx));
        assert!(!wheel(0, 0).scroll(&mut scroll, &cx));
        assert_eq!(scroll.offset(cx.env.now), 0.0);
    }
}
