//! The shell on its way between two shapes, as scenes for the dev
//! renderer. The shapes come from the same springs the window uses, so
//! the images show what one frame of the real movement looks like.

use super::morph::Morph;
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::Size;
use crate::motion::Pace;
use crate::render::{Canvas, Result};
use crate::reveal::Target;
use crate::shell;
use crate::theme::palette::DARK;
use crate::theme::scene::{CLOSING_AT, EMERGING_AT, MARGIN, OPENING_AT};
use crate::theme::shell::{OPEN_HEIGHT, OPEN_WIDTH};

/// Room for the open panel with free space on both sides and below. The
/// top of the stage is the top edge of the screen.
const STAGE: Size = Size::new(OPEN_WIDTH + 2.0 * MARGIN, OPEN_HEIGHT + MARGIN);

pub const SCENES: &[Scene] = &[
    Scene::new("panel-emerging", STAGE, Axes::NONE, emerging),
    Scene::new("panel-opening", STAGE, Axes::NONE, opening),
    Scene::new("panel-closing", STAGE, Axes::NONE, closing),
];

/// Draws the shell a moment after it set off from one shape to another.
fn mid_flight(canvas: &Canvas<'_>, from: Target, to: Target, seconds: f64) -> Result<()> {
    let mut morph = Morph::new(from);
    morph.go(0.0, to, Pace::Full);
    let shape = morph.shape(seconds, canvas.size().width / 2.0);
    shell::paint(canvas, &shape, &DARK)
}

fn emerging(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    mid_flight(canvas, Target::Hidden, Target::Small, EMERGING_AT)
}

fn opening(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    mid_flight(canvas, Target::Small, Target::Open, OPENING_AT)
}

fn closing(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    mid_flight(canvas, Target::Open, Target::Small, CLOSING_AT)
}
