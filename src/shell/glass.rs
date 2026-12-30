//! Draws the shell with glass in its lower part.
//!
//! The top is the black of the bezel, as in the solid look. Below the
//! height of the small notch the black runs out into a dark tint, through
//! which whatever lies behind the panel shimmers. So a small notch is
//! never glass, and the panel turns into it while it opens.

use super::{ShellGeometry, outline, paint};
use crate::geometry::{Direction, Point, Rect};
use crate::platform::bitmap::Pixels;
use crate::render::{Canvas, Figure, FillRule, GradientStop, Paint, Painter, Result};
use crate::theme::color::{SHELL, WHITE};
use crate::theme::glass::{
    EDGE, EDGE_TINT, FADE, FUSE, GRAIN, GRAIN_TILE, SHELL_RIM, SHELL_RIM_WIDTH, TINT,
};

/// How high the glass part of a shell is, in DIPs.
pub fn glass_height(geometry: &ShellGeometry) -> f32 {
    (geometry.height - FUSE).max(0.0)
}

/// Draws the shell. `grain` is the texture of [`grain`], which the caller
/// keeps between frames.
pub fn paint_glass(canvas: &Canvas<'_>, geometry: &ShellGeometry, grain: &Pixels) -> Result<()> {
    let height = glass_height(geometry);
    if height <= 0.0 {
        return paint(canvas, geometry);
    }
    let shape = outline(geometry);
    let body = Figure {
        start: shape.start,
        steps: &shape.steps,
    };
    let tint = tint(height);
    canvas.fill_shape(&[body], FillRule::NonZero, below_the_bezel(height, &tint))?;
    let painter = Painter::new(canvas)?;
    // Where the tint is reached. Above it the specks would show as a line
    // on the black.
    let textured = Rect::new(
        0.0,
        FUSE + FADE,
        canvas.size().width,
        (height - FADE).max(0.0),
    );
    if !textured.is_empty() {
        painter.clip(textured, || canvas.tile(body, grain))?;
    }
    paint_rim(canvas, geometry, height)
}

/// The thin light along the sides and the bottom.
fn paint_rim(canvas: &Canvas<'_>, geometry: &ShellGeometry, height: f32) -> Result<()> {
    let inset = SHELL_RIM_WIDTH / 2.0;
    let inside = outline(&ShellGeometry {
        left: geometry.left + inset,
        width: geometry.width - SHELL_RIM_WIDTH,
        height: geometry.height - inset,
        shoulder: geometry.shoulder,
        // Not smaller, as an exact copy inside would have: this way the
        // line keeps clear of the edge in the corners as well.
        corner: geometry.corner,
    });
    let [shoulder, down, first, along, second, up, _] = inside.steps;
    let steps = [down, first, along, second, up];
    // It starts and ends where the light is still nothing.
    let start = shoulder.end();
    let reach = (height / FADE).min(1.0);
    let light = [
        GradientStop {
            offset: 0.0,
            color: SHELL_RIM.alpha(0.0),
        },
        GradientStop {
            offset: 1.0,
            color: SHELL_RIM.faded(reach),
        },
    ];
    let line = Figure {
        start,
        steps: &steps,
    };
    canvas.trace(line, SHELL_RIM_WIDTH, below_the_bezel(height, &light))
}

/// A gradient over the glass part of the shell, from top to bottom.
fn below_the_bezel(height: f32, stops: &[GradientStop]) -> Paint<'_> {
    let from = Point::new(0.0, FUSE);
    Paint::Linear {
        from,
        to: from.along(Direction::Down, height),
        stops,
    }
}

/// The tint of a glass part `height` high, from top to bottom: from black
/// into the tint, and a little darker again along the edge. A panel on its
/// way out only gets as far as its height allows.
fn tint(height: f32) -> [GradientStop; 4] {
    let height = height.max(f32::MIN_POSITIVE);
    let reached = (height / FADE).min(1.0);
    let color = SHELL.mix(TINT, reached);
    let clear_from = (FADE / height).min(1.0);
    let edge_from = (1.0 - EDGE / height).max(clear_from);
    let stop = |offset, color| GradientStop { offset, color };
    [
        stop(0.0, SHELL),
        stop(clear_from, color),
        stop(edge_from, color),
        stop(
            1.0,
            if edge_from < 1.0 {
                color.mix(EDGE_TINT, reached)
            } else {
                color
            },
        ),
    ]
}

/// The texture: white specks of which the lightest is barely there. The
/// same specks every time, so nothing flickers from frame to frame.
pub fn grain() -> Option<Pixels> {
    let most = (WHITE.a * GRAIN * f32::from(u8::MAX)).round() as u32;
    let mut state = GRAIN_TILE;
    let mut bytes = Vec::with_capacity((GRAIN_TILE * GRAIN_TILE * 4) as usize);
    for _ in 0..GRAIN_TILE * GRAIN_TILE {
        // One step of a simple generator; only its high bits are any good.
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let speck = ((state >> 16) % (most + 1)) as u8;
        // White, multiplied by its opacity.
        bytes.extend([speck; 4]);
    }
    Pixels::new(GRAIN_TILE, GRAIN_TILE, bytes)
}

#[cfg(test)]
mod tests;
