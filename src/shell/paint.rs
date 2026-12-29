//! Draws the shell.

use super::{ShellGeometry, outline};
use crate::render::{Canvas, Result};
use crate::theme;

/// Fills the shell in the black of the display bezel.
pub fn paint(canvas: &Canvas<'_>, geometry: &ShellGeometry) -> Result<()> {
    let shape = outline(geometry);
    canvas.fill_path(shape.start, &shape.steps, theme::color::SHELL)
}
