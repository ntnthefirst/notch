//! Draws the shell.

use super::{ShellGeometry, outline};
use crate::render::{Canvas, Figure, Paint, Result};
use crate::theme::Palette;
use crate::theme::glass::SHELL_RIM_WIDTH;

/// Fills the shell in the colour `palette` has for it: the black of the
/// display bezel in the dark look.
pub fn paint(canvas: &Canvas<'_>, geometry: &ShellGeometry, palette: &Palette) -> Result<()> {
    let shape = outline(geometry);
    canvas.fill_path(shape.start, &shape.steps, palette.shell)?;
    paint_edge(canvas, geometry, palette)
}

/// The shape of a line that runs along the inside of the shell.
pub(super) fn inside(geometry: &ShellGeometry) -> ShellGeometry {
    let inset = SHELL_RIM_WIDTH / 2.0;
    ShellGeometry {
        left: geometry.left + inset,
        width: geometry.width - SHELL_RIM_WIDTH,
        height: geometry.height - inset,
        // Not smaller, as an exact copy inside would have: this way the
        // line keeps clear of the edge in the corners as well.
        ..*geometry
    }
}

/// The thin line that sets the shell off from what lies below it, in a
/// look that needs one. The top stays open: there is the edge of the
/// screen.
pub(super) fn paint_edge(
    canvas: &Canvas<'_>,
    geometry: &ShellGeometry,
    palette: &Palette,
) -> Result<()> {
    if palette.edge.a <= 0.0 || geometry.height <= SHELL_RIM_WIDTH {
        return Ok(());
    }
    let shape = outline(&inside(geometry));
    let line = Figure {
        start: shape.start,
        steps: &shape.steps,
    };
    canvas.trace(line, SHELL_RIM_WIDTH, Paint::Solid(palette.edge))
}
