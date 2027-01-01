//! The UI kit as scenes for the dev renderer: every element in every
//! state, on the shell and on a solid card, in two contrast themes, and
//! with words that are too long.

mod content;
mod controls;
mod pictures;
mod words;

#[cfg(test)]
mod tests;

use super::{Env, Interaction, Kit, Ui};
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::{Rect, Size};
use crate::motion::Pace;
use crate::render::{Canvas, Result};
use crate::theme::color::WHITE;
use crate::theme::gallery::{DESERT, NIGHT_SKY, PAD, SETTLED};
use crate::theme::glass::{GLASS, GLASS_LIGHT, glaze};
use crate::theme::kit::{CARET_BLINK, RADIUS_CARD};
use crate::theme::palette::{DARK, LIGHT};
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
    Scene::new(
        "kit-controls-glass",
        controls::SIZE,
        Axes::NONE,
        controls_glass,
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
    Scene::new(
        "light-kit-controls",
        controls::SIZE,
        Axes::NONE,
        |to, as_| controls::draw(to, as_, &LIGHT_SHELL).map(drop),
    ),
    Scene::new("light-kit-glass", controls::SIZE, Axes::NONE, |to, as_| {
        controls::draw(to, as_, &on_glass(GLASS_LIGHT, DARK.shell)).map(drop)
    }),
    Scene::new("light-kit-content", content::SIZE, Axes::NONE, |to, as_| {
        content::draw(to, as_, &LIGHT_SHELL).map(drop)
    }),
    Scene::new("kit-long-words", words::SIZE, Axes::LANG, long_words),
    Scene::new("kit-type", words::TYPE_SIZE, Axes::NONE, type_sizes),
];

fn controls(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    controls::draw(canvas, variant, &SHELL).map(drop)
}

fn controls_solid(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    controls::draw(canvas, variant, &SOLID).map(drop)
}

/// On the glass of the panel over a white page: the lightest it gets.
fn controls_glass(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    controls::draw(canvas, variant, &on_glass(GLASS, WHITE)).map(drop)
}

fn on_glass(palette: Palette, backdrop: Color) -> Sheet {
    Sheet {
        palette,
        ground: glaze(&palette).tint.over(backdrop),
    }
}

fn content(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    content::draw(canvas, variant, &SHELL).map(drop)
}

fn content_solid(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    content::draw(canvas, variant, &SOLID).map(drop)
}

fn contrast_controls(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    controls::draw(canvas, variant, &CONTRAST).map(drop)
}

fn contrast_content(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    content::draw(canvas, variant, &CONTRAST).map(drop)
}

fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    controls::draw(canvas, variant, &CONTRAST_LIGHT).map(drop)
}

fn long_words(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    words::draw(canvas, variant).map(drop)
}

fn type_sizes(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    words::draw_type(canvas, variant).map(drop)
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
const LIGHT_SHELL: Sheet = Sheet {
    palette: LIGHT,
    ground: LIGHT.shell,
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
/// The kit is handed back with what it recorded of the last one.
fn show(
    canvas: &Canvas<'_>,
    variant: &Variant,
    sheet: &Sheet,
    pose: impl FnOnce(&mut Interaction),
    page: impl FnMut(&mut Ui<'_>, Rect) -> Result<()>,
) -> Result<Kit> {
    show_acting(canvas, variant, sheet, pose, |_| {}, page)
}

/// Draws a sheet as [`show`] does, with `act` using the kit between the
/// two frames, as a user does between seeing one frame and the next:
/// keys for the field that was just drawn, a value that changes.
fn show_acting(
    canvas: &Canvas<'_>,
    variant: &Variant,
    sheet: &Sheet,
    pose: impl FnOnce(&mut Interaction),
    act: impl FnOnce(&mut Kit),
    mut page: impl FnMut(&mut Ui<'_>, Rect) -> Result<()>,
) -> Result<Kit> {
    let mut kit = Kit::new()?;
    pose(kit.interaction_mut());
    let size = canvas.size();
    let panel = Rect::new(0.0, 0.0, size.width, size.height).grown(-MARGIN);
    let mut act = Some(act);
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
        if let Some(act) = act.take() {
            act(&mut kit);
        }
    }
    Ok(kit)
}
