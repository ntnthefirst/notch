//! A slider: a value between two ends, set by dragging a knob.

use super::context::Shown;
use super::visuals::Levels;
use super::{Id, Role, Ui, Value};
use crate::geometry::{Point, Rect};
use crate::render::Result;
use crate::theme::kit::{DISABLED_FILL, HOVER_LIFT, SLIDER_KNOB, SLIDER_KNOB_ACTIVE, SLIDER_TRACK};
use crate::theme::{Color, Palette};

/// A slider and its state.
#[derive(Clone, Copy, Debug)]
pub struct Slider<'t> {
    pub name: &'t str,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    /// The distance between two values it can take; zero for any value.
    pub step: f32,
    pub disabled: bool,
}

impl<'t> Slider<'t> {
    /// A slider from 0 to 1 that takes any value in between.
    pub const fn new(name: &'t str, value: f32) -> Self {
        Self {
            name,
            value,
            min: 0.0,
            max: 1.0,
            step: 0.0,
            disabled: false,
        }
    }

    pub const fn range(self, min: f32, max: f32) -> Self {
        Self { min, max, ..self }
    }

    pub const fn step(self, step: f32) -> Self {
        Self { step, ..self }
    }

    pub const fn disabled(self, disabled: bool) -> Self {
        Self { disabled, ..self }
    }

    /// The value as a share of the way from one end to the other.
    fn share(&self) -> f32 {
        let span = self.max - self.min;
        if span.abs() > f32::EPSILON && self.value.is_finite() {
            ((self.value - self.min) / span).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

impl Ui<'_> {
    /// A slider over the width of `rect`. All of `rect` takes the pointer.
    pub fn slider(&mut self, id: Id, rect: Rect, slider: Slider<'_>) -> Result<()> {
        let rect = self.snap_rect(rect);
        self.frame
            .add(id, Role::Slider, rect)
            .name(slider.name)
            .value(Value::Range {
                now: slider.value,
                min: slider.min,
                max: slider.max,
                step: slider.step,
            })
            .disabled(slider.disabled);
        let held = self.input.pointing(id).pressed;
        let levels = self.look(
            id,
            Shown {
                disabled: slider.disabled,
                value: slider.share(),
                // Under the pointer the knob is where the pointer is.
                direct: held,
                ..Shown::default()
            },
        );
        let groove = self.snap_rect(groove(rect));
        let center = knob_center(rect, levels.value);
        let radius = knob_radius(&levels);
        let around = Rect::new(center.x, center.y, 0.0, 0.0).grown(radius);
        self.focus_ring(around, radius, levels.focus, false);
        let (track, filled, knob) = colors(self.env.palette, &levels, slider.disabled);
        let round = groove.height() / 2.0;
        self.surface(groove, round, track, self.env.palette.rim);
        let done = Rect::new(
            groove.left(),
            groove.top(),
            (center.x - groove.left()).max(groove.height()),
            groove.height(),
        );
        self.painter.fill_rounded(done, round, filled);
        self.painter.fill_circle(center, radius, knob);
        Ok(())
    }
}

/// The colours of the groove, of the part of it that is filled, and of
/// the knob.
fn colors(palette: &Palette, levels: &Levels, disabled: bool) -> (Color, Color, Color) {
    if disabled {
        let faint = palette.text_disabled;
        (palette.track.faded(DISABLED_FILL), faint, faint)
    } else {
        let lifted = palette.track.mix(palette.knob, HOVER_LIFT * levels.hover);
        (lifted, palette.accent, palette.knob)
    }
}

/// The groove: over the whole width, in the middle of the height.
fn groove(rect: Rect) -> Rect {
    Rect::new(
        rect.left(),
        rect.center().y - SLIDER_TRACK / 2.0,
        rect.width(),
        SLIDER_TRACK,
    )
}

/// Where the middle of the knob is when the value is `share` of the way.
/// The knob stays inside the slider at both ends, which is also how a
/// point is turned back into a value while it is dragged.
fn knob_center(rect: Rect, share: f32) -> Point {
    let inset = SLIDER_KNOB_ACTIVE / 2.0;
    let travel = (rect.width() - 2.0 * inset).max(0.0);
    Point::new(
        rect.left() + inset + travel * share.clamp(0.0, 1.0),
        rect.center().y,
    )
}

/// The knob grows a little under the pointer and while it is dragged.
fn knob_radius(levels: &Levels) -> f32 {
    (SLIDER_KNOB + (SLIDER_KNOB_ACTIVE - SLIDER_KNOB) * levels.active()) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{Action, Event, Frame, Interaction};

    const ID: Id = Id::new("volume");
    const RECT: Rect = Rect::new(20.0, 10.0, 216.0, 20.0);

    #[test]
    fn the_knob_travels_between_the_ends_and_stays_inside() {
        assert_eq!(knob_center(RECT, 0.0), Point::new(28.0, 20.0));
        assert_eq!(knob_center(RECT, 0.5), Point::new(128.0, 20.0));
        assert_eq!(knob_center(RECT, 1.0), Point::new(228.0, 20.0));
        assert_eq!(knob_center(RECT, 4.0), Point::new(228.0, 20.0));
    }

    #[test]
    fn a_click_on_the_knob_keeps_the_value_it_shows() {
        // What is drawn and what a point means must be the same mapping.
        for share in [0.0, 0.25, 0.5, 1.0] {
            let mut frame = Frame::default();
            frame.add(ID, Role::Slider, RECT).value(Value::Range {
                now: 0.0,
                min: 0.0,
                max: 1.0,
                step: 0.0,
            });
            let mut input = Interaction::default();
            let at = knob_center(RECT, share);
            match input.handle(&frame, Event::Down(at), 0.0) {
                Action::Adjust { value, .. } => assert!((value - share).abs() < 1.0e-5),
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn the_share_of_a_value_is_safe_for_any_range() {
        let slider = Slider::new("x", 30.0).range(20.0, 40.0);
        assert_eq!(slider.share(), 0.5);
        assert_eq!(Slider::new("x", 5.0).range(1.0, 1.0).share(), 0.0);
        assert_eq!(Slider::new("x", f32::NAN).share(), 0.0);
        assert_eq!(Slider::new("x", 9.0).share(), 1.0);
    }

    #[test]
    fn the_groove_lies_in_the_middle() {
        assert_eq!(groove(RECT), Rect::new(20.0, 18.0, 216.0, 4.0));
    }

    #[test]
    fn the_knob_grows_when_it_is_used() {
        let rest = Levels::default();
        let used = Levels { hover: 1.0, ..rest };
        assert_eq!(knob_radius(&rest), SLIDER_KNOB / 2.0);
        assert_eq!(knob_radius(&used), SLIDER_KNOB_ACTIVE / 2.0);
    }
}
