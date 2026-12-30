//! What the buttons do on the shell: clicks and drags. The reports of the
//! buttons go in; what the user meant comes out. What a
//! gesture leads to depends on what the panel shows, and is decided
//! elsewhere.

use crate::geometry::Point;
use crate::platform::message::Button;
use crate::theme::panel::CLICK_SLOP;

/// Something the user did on the shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// The primary button is held and the pointer is this far above where
    /// it went down, in DIPs. Negative when it is below.
    Drag { up: f32 },
    /// The primary button went down and up in one place.
    Click,
    /// The middle button went down and up in one place.
    MiddleClick,
}

/// Follows the pointer from one report to the next.
#[derive(Debug, Default)]
pub struct Gestures {
    primary: Option<Press>,
    middle: Option<Point>,
}

#[derive(Debug)]
struct Press {
    at: Point,
    dragging: bool,
}

impl Gestures {
    /// A button went down on the shell.
    pub fn pressed(&mut self, button: Button, at: Point) {
        match button {
            Button::Primary => {
                self.primary = Some(Press {
                    at,
                    dragging: false,
                });
            }
            Button::Middle => self.middle = Some(at),
        }
    }

    /// The pointer moved.
    pub fn moved(&mut self, at: Point) -> Option<Gesture> {
        let press = self.primary.as_mut()?;
        press.dragging |= !near(press.at, at);
        press.dragging.then_some(Gesture::Drag {
            up: press.at.y - at.y,
        })
    }

    /// A button came up.
    pub fn released(&mut self, button: Button, at: Point) -> Option<Gesture> {
        match button {
            Button::Primary => {
                let press = self.primary.take()?;
                (!press.dragging && near(press.at, at)).then_some(Gesture::Click)
            }
            Button::Middle => {
                let down = self.middle.take()?;
                near(down, at).then_some(Gesture::MiddleClick)
            }
        }
    }

    /// Windows stopped sending the pointer here: whatever was going on is
    /// over, and no click follows.
    pub fn cancelled(&mut self) {
        self.primary = None;
        self.middle = None;
    }

    /// Whether a button is down that went down on the shell. While it is,
    /// the pointer has to stay ours wherever it goes.
    pub fn holding(&self) -> bool {
        self.primary.is_some() || self.middle.is_some()
    }
}

fn near(a: Point, b: Point) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= CLICK_SLOP
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Point = Point::new(100.0, 20.0);

    #[test]
    fn down_and_up_in_one_place_is_a_click() {
        let mut gestures = Gestures::default();
        gestures.pressed(Button::Primary, DOWN);
        assert!(gestures.holding());
        assert_eq!(gestures.moved(Point::new(102.0, 21.0)), None);
        assert_eq!(
            gestures.released(Button::Primary, Point::new(102.0, 21.0)),
            Some(Gesture::Click)
        );
        assert!(!gestures.holding());
    }

    #[test]
    fn moving_away_while_holding_is_a_drag_and_never_a_click() {
        let mut gestures = Gestures::default();
        gestures.pressed(Button::Primary, DOWN);
        assert_eq!(
            gestures.moved(Point::new(100.0, 10.0)),
            Some(Gesture::Drag { up: 10.0 })
        );
        // Back at the start it is still the same drag.
        assert_eq!(gestures.moved(DOWN), Some(Gesture::Drag { up: 0.0 }));
        assert_eq!(
            gestures.moved(Point::new(100.0, 26.0)),
            Some(Gesture::Drag { up: -6.0 })
        );
        assert_eq!(gestures.released(Button::Primary, DOWN), None);
    }

    #[test]
    fn moving_without_a_button_is_nothing() {
        let mut gestures = Gestures::default();
        assert_eq!(gestures.moved(Point::new(1.0, 1.0)), None);
        assert_eq!(gestures.released(Button::Primary, DOWN), None);
        assert_eq!(gestures.released(Button::Middle, DOWN), None);
    }

    #[test]
    fn the_middle_button_clicks_on_its_own() {
        let mut gestures = Gestures::default();
        gestures.pressed(Button::Middle, DOWN);
        assert_eq!(gestures.moved(Point::new(300.0, 300.0)), None);
        assert_eq!(
            gestures.released(Button::Middle, Point::new(300.0, 300.0)),
            None
        );
        gestures.pressed(Button::Middle, DOWN);
        assert_eq!(
            gestures.released(Button::Middle, DOWN),
            Some(Gesture::MiddleClick)
        );
    }

    #[test]
    fn losing_the_pointer_ends_a_press_without_a_click() {
        let mut gestures = Gestures::default();
        gestures.pressed(Button::Primary, DOWN);
        gestures.pressed(Button::Middle, DOWN);
        gestures.cancelled();
        assert!(!gestures.holding());
        assert_eq!(gestures.released(Button::Primary, DOWN), None);
        assert_eq!(gestures.released(Button::Middle, DOWN), None);
    }
}
