//! A switch: on or off, and it says so by where its knob is.

use super::context::Shown;
use super::layout::{Align, place};
use super::visuals::Levels;
use super::{Id, Role, Ui, Value};
use crate::geometry::{Rect, Size};
use crate::render::Result;
use crate::theme::Palette;
use crate::theme::kit::{
    DISABLED_FILL, HOVER_LIFT, SWITCH_HEIGHT, SWITCH_INSET, SWITCH_STRETCH, SWITCH_WIDTH,
};

/// The size every switch has.
pub const SWITCH: Size = Size::new(SWITCH_WIDTH, SWITCH_HEIGHT);

impl Ui<'_> {
    /// A switch called `name`, in the middle of `rect`. All of `rect`
    /// takes the click, so a whole row can be its target.
    pub fn switch(
        &mut self,
        id: Id,
        rect: Rect,
        name: &str,
        on: bool,
        disabled: bool,
    ) -> Result<()> {
        self.frame
            .add(id, Role::Switch, rect)
            .name(name)
            .value(Value::Toggle(on))
            .disabled(disabled);
        let levels = self.look(
            id,
            Shown {
                disabled,
                on,
                ..Shown::default()
            },
        );
        let body = self.snap_rect(place(SWITCH, rect, Align::Center, Align::Center));
        let palette = self.env.palette;
        let radius = body.height() / 2.0;
        self.focus_ring(body, radius, levels.focus, false);
        let (groove, knob_color) = colors(palette, &levels, disabled);
        self.surface(body, radius, groove, palette.rim);
        let knob = knob(body, &levels);
        self.painter
            .fill_rounded(knob, knob.height() / 2.0, knob_color);
        Ok(())
    }
}

fn colors(
    palette: &Palette,
    levels: &Levels,
    disabled: bool,
) -> (crate::theme::Color, crate::theme::Color) {
    let on = levels.on.clamp(0.0, 1.0);
    let groove = palette
        .track
        .mix(palette.knob, HOVER_LIFT * levels.hover)
        .mix(
            palette
                .accent_fill
                .mix(palette.accent_fill_hover, levels.hover),
            on,
        );
    if disabled {
        (groove.faded(DISABLED_FILL), palette.text_disabled)
    } else {
        // On the accent the knob is whatever reads on the accent.
        (groove, palette.knob.mix(palette.on_accent, on))
    }
}

/// Where the knob is: at the left when off, at the right when on, and
/// stretched towards the middle while the switch is held down.
fn knob(body: Rect, levels: &Levels) -> Rect {
    let height = body.height() - 2.0 * SWITCH_INSET;
    let width = height + SWITCH_STRETCH * levels.press.clamp(0.0, 1.0);
    let travel = body.width() - 2.0 * SWITCH_INSET - width;
    let left = body.left() + SWITCH_INSET + travel * levels.on.clamp(0.0, 1.0);
    Rect::new(left, body.top() + SWITCH_INSET, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::DARK;

    const BODY: Rect = Rect::new(100.0, 10.0, SWITCH_WIDTH, SWITCH_HEIGHT);
    const OFF: Levels = Levels {
        hover: 0.0,
        press: 0.0,
        focus: 0.0,
        on: 0.0,
        value: 0.0,
    };
    const ON: Levels = Levels { on: 1.0, ..OFF };

    #[test]
    fn the_knob_is_left_when_off_and_right_when_on() {
        assert_eq!(knob(BODY, &OFF), Rect::new(102.0, 12.0, 16.0, 16.0));
        assert_eq!(knob(BODY, &ON), Rect::new(118.0, 12.0, 16.0, 16.0));
    }

    #[test]
    fn a_held_knob_stretches_towards_the_middle() {
        let held = |levels: Levels| {
            knob(
                BODY,
                &Levels {
                    press: 1.0,
                    ..levels
                },
            )
        };
        assert_eq!(held(OFF), Rect::new(102.0, 12.0, 20.0, 16.0));
        assert_eq!(held(ON), Rect::new(114.0, 12.0, 20.0, 16.0));
    }

    #[test]
    fn a_spring_that_overshoots_keeps_the_knob_inside() {
        let over = Levels { on: 1.2, ..OFF };
        assert_eq!(knob(BODY, &over), knob(BODY, &ON));
    }

    #[test]
    fn the_groove_fills_with_the_accent_when_on() {
        assert_eq!(colors(&DARK, &OFF, false), (DARK.track, DARK.knob));
        assert_eq!(
            colors(&DARK, &ON, false),
            (DARK.accent_fill, DARK.on_accent)
        );
        let (groove, knob) = colors(&DARK, &ON, true);
        assert_eq!(groove, DARK.accent_fill.faded(DISABLED_FILL));
        assert_eq!(knob, DARK.text_disabled);
    }
}
