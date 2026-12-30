//! The UI kit as scenes for the dev renderer: every element in every
//! state, on the shell and on a solid card, in two contrast themes, and
//! with words that are too long.

mod content;
mod controls;
mod words;

use super::{Env, Interaction, Kit, Ui};
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::{Rect, Size};
use crate::motion::Pace;
use crate::render::{Canvas, Painter, Result};
use crate::theme::gallery::{DESERT, MARK_ARM, MARK_LINE, NIGHT_SKY, PAD, SETTLED};
use crate::theme::kit::{CARET_BLINK, RADIUS_CARD};
use crate::theme::palette::DARK;
use crate::theme::scene::MARGIN;
use crate::theme::{Color, Palette};

pub const SCENES: &[Scene] = &[
    Scene::new("kit-controls", controls::SIZE, Axes::NONE, controls),
    Scene::new(
        "kit-controls-solid",
        controls::SIZE,
        Axes::NONE,
        controls_solid,
    ),
    Scene::new("kit-content", content::SIZE, Axes::NONE, content),
    Scene::new(
        "kit-content-solid",
        content::SIZE,
        Axes::NONE,
        content_solid,
    ),
    Scene::new(
        "kit-contrast-controls",
        controls::SIZE,
        Axes::NONE,
        contrast_controls,
    ),
    Scene::new(
        "kit-contrast-content",
        content::SIZE,
        Axes::NONE,
        contrast_content,
    ),
    Scene::new(
        "kit-contrast-light",
        controls::SIZE,
        Axes::NONE,
        contrast_light,
    ),
    Scene::new("kit-long-words", words::SIZE, Axes::LANG, words::draw),
    Scene::new("kit-type", words::TYPE_SIZE, Axes::NONE, words::draw_type),
];

fn controls(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    controls::draw(canvas, variant, &SHELL)
}

fn controls_solid(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    controls::draw(canvas, variant, &SOLID)
}

fn content(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    content::draw(canvas, variant, &SHELL)
}

fn content_solid(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    content::draw(canvas, variant, &SOLID)
}

fn contrast_controls(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    controls::draw(canvas, variant, &CONTRAST)
}

fn contrast_content(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    content::draw(canvas, variant, &CONTRAST)
}

fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    controls::draw(canvas, variant, &CONTRAST_LIGHT)
}

/// What a sheet is drawn with.
struct Sheet {
    palette: Palette,
    /// What lies behind the elements: the shell, or a solid card.
    ground: Color,
}

const SHELL: Sheet = Sheet {
    palette: DARK,
    ground: DARK.shell,
};
const SOLID: Sheet = Sheet {
    palette: DARK,
    ground: DARK.surface,
};
const CONTRAST: Sheet = Sheet {
    palette: Palette::high_contrast(&NIGHT_SKY),
    ground: NIGHT_SKY.window,
};
const CONTRAST_LIGHT: Sheet = Sheet {
    palette: Palette::high_contrast(&DESERT),
    ground: DESERT.window,
};

/// The size of the image for a sheet with `width` by `height` of content.
const fn stage(width: f32, height: f32) -> Size {
    Size::new(width + 2.0 * (PAD + MARGIN), height + 2.0 * (PAD + MARGIN))
}

/// Draws a sheet. `pose` forces the states that pointer and keyboard
/// would give; `page` draws the elements in the rectangle it is handed.
/// Two frames are drawn, the second long after the first, so what is seen
/// is the kit at rest after a real change of state, not its first frame.
fn show(
    canvas: &Canvas<'_>,
    variant: &Variant,
    sheet: &Sheet,
    pose: impl FnOnce(&mut Interaction),
    mut page: impl FnMut(&mut Ui<'_>, Rect) -> Result<()>,
) -> Result<()> {
    let mut kit = Kit::new()?;
    pose(kit.interaction_mut());
    let size = canvas.size();
    let panel = Rect::new(0.0, 0.0, size.width, size.height).grown(-MARGIN);
    for now in [0.0, SETTLED] {
        let env = Env {
            scale: variant.scale.factor(),
            now,
            pace: Pace::Full,
            palette: &sheet.palette,
            caret_blink: Some(CARET_BLINK),
        };
        kit.paint(canvas, &env, |ui| {
            ui.painter().fill_rounded(panel, RADIUS_CARD, sheet.ground);
            page(ui, panel.grown(-PAD))
        })?;
    }
    Ok(())
}

/// A plus, standing in for an icon.
fn plus(painter: &Painter<'_>, square: Rect, color: Color) -> Result<()> {
    let center = square.center();
    let (arm, line) = (MARK_ARM, MARK_LINE);
    let across = Rect::new(center.x - arm / 2.0, center.y - line / 2.0, arm, line);
    let down = Rect::new(center.x - line / 2.0, center.y - arm / 2.0, line, arm);
    painter.fill_rounded(across, line / 2.0, color);
    painter.fill_rounded(down, line / 2.0, color);
    Ok(())
}

/// A ring with a bar through it, standing in for the icon of a failure.
fn stop(painter: &Painter<'_>, square: Rect, color: Color) -> Result<()> {
    let center = square.center();
    let radius = (square.width() - MARK_LINE) / 2.0;
    painter.stroke_circle(center, radius, MARK_LINE, color);
    let bar = Rect::new(
        center.x - radius / 2.0,
        center.y - MARK_LINE / 2.0,
        radius,
        MARK_LINE,
    );
    painter.fill_rounded(bar, MARK_LINE / 2.0, color);
    Ok(())
}
