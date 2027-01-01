//! The shell as scenes for the dev renderer.

use super::{ShellGeometry, paint};
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::Size;
use crate::render::{Canvas, Result};
use crate::theme::palette::DARK;
use crate::theme::scene::MARGIN;
use crate::theme::shell::{OPEN_HEIGHT, OPEN_WIDTH, SMALL_HEIGHT, SMALL_WIDTH};

pub const SCENES: &[Scene] = &[
    Scene::new(
        "shell-small",
        stage(SMALL_WIDTH, SMALL_HEIGHT),
        Axes::NONE,
        small,
    ),
    Scene::new(
        "shell-open",
        stage(OPEN_WIDTH, OPEN_HEIGHT),
        Axes::NONE,
        open,
    ),
];

/// Room for a shell body with free space on both sides and below. The top
/// of the stage is the top edge of the screen.
const fn stage(width: f32, height: f32) -> Size {
    Size::new(width + 2.0 * MARGIN, height + MARGIN)
}

fn small(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    paint(canvas, &ShellGeometry::small(MARGIN), &DARK)
}

fn open(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    paint(canvas, &ShellGeometry::open(MARGIN), &DARK)
}
