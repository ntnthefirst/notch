//! The light on a piece of glass: a soft glow from above, a faint shadow
//! along the lower edge, and a thin line that is brightest at the top.
//!
//! It lies over the surface of a control. What the control is filled with
//! says how it stands; pressing it makes that fill lighter, and the light
//! goes with it.

use super::Ui;
use super::layout;
use crate::geometry::{Point, Rect};
use crate::render::{GradientStop, Paint, Painter, Result};
use crate::theme::Color;
use crate::theme::glass::{
    BUBBLE_GLOW_ENDS, BUBBLE_LINE, BUBBLE_RIM_WIDTH, BUBBLE_SHADE_FROM, Glaze, SHADE_REACH,
    SHADE_SHARE, SHEEN_REACH, SHEEN_SHARE, glaze,
};
use crate::theme::kit::RIM_PX;

/// The glow and the shadow on a surface `height` high, as stops from its
/// top to its bottom.
fn light(glaze: &Glaze, height: f32, strength: f32) -> [GradientStop; 4] {
    let height = height.max(f32::MIN_POSITIVE);
    let glow = SHEEN_SHARE.min(SHEEN_REACH / height);
    let shadow = 1.0 - SHADE_SHARE.min(SHADE_REACH / height);
    [
        stop(0.0, glaze.sheen.faded(strength)),
        stop(glow, glaze.sheen.alpha(0.0)),
        stop(shadow, glaze.shade.alpha(0.0)),
        stop(1.0, glaze.shade.faded(strength)),
    ]
}

/// The line around it, in the colour of the rim.
fn edge(glaze: &Glaze, rim: Color) -> [GradientStop; 3] {
    let [top, middle, bottom] = glaze.rim_steps;
    let times = |factor: f32| rim.alpha((rim.a * factor).min(1.0));
    [
        stop(0.0, times(top)),
        stop(0.5, times(middle)),
        stop(1.0, times(bottom)),
    ]
}

const fn stop(offset: f32, color: Color) -> GradientStop {
    GradientStop { offset, color }
}

fn downwards(rect: Rect, stops: &[GradientStop]) -> Paint<'_> {
    Paint::Linear {
        from: rect.origin,
        to: Point::new(rect.left(), rect.bottom()),
        stops,
    }
}

/// A line of `width` DIPs in whole pixels at `scale`, and at least one.
fn whole_pixels(width: f32, scale: f32) -> f32 {
    layout::snap(width, scale).max(layout::hairline(scale))
}

impl Ui<'_> {
    /// Draws a card: the surface that groups what belongs together. It is
    /// a piece of glass in the glass look, and otherwise the solid surface
    /// with its rim.
    pub fn card(&self, rect: Rect, radius: f32) {
        let palette = self.env.palette;
        self.surface(rect, radius, palette.surface, palette.rim);
    }

    /// Draws a bubble with round ends, `strength` of the way there: in one
    /// colour, or of clear glass without a `fill`. It lies on the plain
    /// top of the panel, so it is the same in the glass look and in the
    /// solid one. A contrast theme has no colours of its own, and gets its
    /// outline.
    pub fn bubble(&self, rect: Rect, strength: f32, fill: Option<Color>) -> Result<()> {
        let radius = rect.height() / 2.0;
        let palette = self.env.palette;
        if palette.ink_active.is_some() {
            let width = whole_pixels(BUBBLE_LINE, self.env.scale);
            let inside = rect.grown(-width / 2.0);
            let line = palette.rim.faded(strength);
            self.painter
                .stroke_rounded(inside, radius - width / 2.0, width, line);
            return Ok(());
        }
        if let Some(fill) = fill {
            self.painter
                .fill_rounded(rect, radius, fill.faded(strength));
            return Ok(());
        }
        let glaze = glaze(palette);
        let [top, middle, bottom] = glaze.bubble_fill.map(|fill| fill.faded(strength));
        let fill = [
            stop(0.0, top),
            stop(BUBBLE_GLOW_ENDS, middle),
            stop(1.0, bottom),
        ];
        self.painter
            .paint_rounded(rect, radius, downwards(rect, &fill))?;
        let shade = [
            stop(BUBBLE_SHADE_FROM, glaze.bubble_shade.alpha(0.0)),
            stop(1.0, glaze.bubble_shade.faded(strength)),
        ];
        self.painter
            .paint_rounded(rect, radius, downwards(rect, &shade))?;
        let [top, middle, bottom] = glaze.bubble_rim.map(|rim| rim.faded(strength));
        let rim = [stop(0.0, top), stop(0.5, middle), stop(1.0, bottom)];
        let width = whole_pixels(BUBBLE_RIM_WIDTH, self.env.scale);
        let inside = rect.grown(-width / 2.0);
        self.painter
            .trace_rounded(inside, radius - width / 2.0, width, downwards(rect, &rim))
    }

    /// Draws the light on the glass in `rect`. `rim` is the colour of its
    /// edge, and as faint as the control itself is right now.
    pub(super) fn shine(&self, rect: Rect, radius: f32, rim: Color) -> Result<()> {
        let whole = self.env.palette.rim.a.max(f32::MIN_POSITIVE);
        let strength = (rim.a / whole).min(1.0);
        let width = layout::pixels(RIM_PX, self.env.scale);
        let glaze = glaze(self.env.palette);
        let light = light(glaze, rect.height(), strength);
        let edge = edge(glaze, rim);
        shine(self.painter, rect, radius, (&light, &edge), width)
    }
}

fn shine(
    painter: &Painter<'_>,
    rect: Rect,
    radius: f32,
    (light, edge): (&[GradientStop], &[GradientStop]),
    width: f32,
) -> Result<()> {
    painter.paint_rounded(rect, radius, downwards(rect, light))?;
    let inside = rect.grown(-width / 2.0);
    painter.trace_rounded(inside, radius - width / 2.0, width, downwards(rect, edge))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::glass::{DARK_GLAZE, GLASS, GLASS_LIGHT};

    #[test]
    fn the_light_never_crosses_the_shadow() {
        for height in [0.0, 2.0, 6.0, 28.0, 64.0, 160.0] {
            let stops = light(&DARK_GLAZE, height, 1.0);
            assert!(
                stops
                    .windows(2)
                    .all(|pair| pair[0].offset <= pair[1].offset),
                "{height}: {stops:?}"
            );
        }
    }

    #[test]
    fn a_tall_card_keeps_the_light_near_its_edges() {
        let stops = light(&DARK_GLAZE, 200.0, 1.0);
        assert!((stops[1].offset * 200.0 - SHEEN_REACH).abs() < 0.01);
        assert!(((1.0 - stops[2].offset) * 200.0 - SHADE_REACH).abs() < 0.01);
    }

    #[test]
    fn a_control_that_fades_takes_its_light_along() {
        let stops = light(&DARK_GLAZE, 28.0, 0.0);
        assert!(stops.iter().all(|stop| stop.color.a == 0.0));
        let faint = edge(&DARK_GLAZE, GLASS.rim.faded(0.5));
        assert!(faint[0].color.a < edge(&DARK_GLAZE, GLASS.rim)[0].color.a);
    }

    #[test]
    fn the_edge_shows_most_where_the_light_or_its_shadow_falls() {
        let of = |palette| edge(glaze(palette), palette.rim).map(|stop| stop.color.a);
        let [top, middle, bottom] = of(&GLASS);
        assert!(top > bottom && bottom > middle);
        let [top, _, bottom] = of(&GLASS_LIGHT);
        assert!(bottom > top);
    }
}
