//! The band along the top of the open panel: the bubble of the page
//! switcher on its way, held down and in a contrast theme, and the two
//! buttons in the corner.

use super::panel::tab_center;
use super::{OPEN, Stage, World};
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::Point;
use crate::pages::{Input, PageId};
use crate::render::{Canvas, Result};
use crate::settings::general::Mode;
use crate::theme::Palette;
use crate::theme::gallery::{DESERT, NIGHT_SKY, SETTLED, UNDER_WAY};
use crate::theme::pages::{BAND, CORNER_INSET, TAB, TAB_STEP};
use crate::theme::scene::MARGIN;
use crate::theme::shell::OPEN_WIDTH;

pub const SCENES: &[Scene] = &[
    Scene::new("bar-flowing", OPEN, Axes::NONE, flowing),
    Scene::new("bar-between", OPEN, Axes::NONE, between),
    Scene::new("bar-hovered", OPEN, Axes::NONE, hovered),
    Scene::new("bar-held", OPEN, Axes::NONE, held),
    Scene::new("bar-settings", OPEN, Axes::LANG, settings),
    Scene::new("bar-pinned", OPEN, Axes::LANG, pinned),
    Scene::new("bar-contrast", OPEN, Axes::NONE, contrast),
    Scene::new("bar-contrast-light", OPEN, Axes::NONE, contrast_light),
];

/// The tabs the pointer comes to: the next but two, and far away.
const NEAR: usize = 3;
const FAR: usize = 8;

/// What the pointer does before the picture is taken.
struct Act {
    /// Where it goes, and whether the button goes down there.
    to: Point,
    held: bool,
    /// How long after that the picture is taken.
    after: f64,
    pinned: bool,
}

/// The home page, a while after the panel opened, with what the user does
/// there.
fn show(canvas: &Canvas<'_>, variant: &Variant, palette: Option<Palette>, act: Act) -> Result<()> {
    let mut world = World::new(variant.lang);
    if let Some(palette) = palette {
        world.palette = palette;
    }
    let mut stage = Stage::new(canvas, variant, PageId::Home)?;
    if act.pinned {
        stage.host.set_pinned(Mode::AlwaysVisible);
    }
    stage.draw(&world)?;
    world.wait(SETTLED);
    stage.act(&world, |host, cx| {
        host.input(Input::Move(act.to), cx);
        if act.held {
            let down = Input::Down {
                at: act.to,
                shift: false,
                ctrl: false,
            };
            host.input(down, cx);
        }
    });
    stage.draw(&world)?;
    world.wait(act.after);
    stage.draw(&world)?;
    if act.after >= SETTLED {
        // The tooltip that came up has faded in.
        world.wait(SETTLED);
        stage.draw(&world)?;
    }
    Ok(())
}

/// The pointer on the tab at `index`, `after` seconds ago.
fn at_tab(index: usize, after: f64) -> Act {
    Act {
        to: tab_center(index, PageId::ALL.len()),
        held: false,
        after,
        pinned: false,
    }
}

/// The pointer at rest on one of the two buttons, counted from the right.
fn at_corner(from_right: f32) -> Act {
    let right = MARGIN + OPEN_WIDTH - CORNER_INSET - TAB / 2.0;
    Act {
        to: Point::new(right - from_right * TAB_STEP, BAND / 2.0),
        held: false,
        after: SETTLED,
        pinned: false,
    }
}

/// The bubble in full flight along the row.
fn flowing(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, None, at_tab(FAR, UNDER_WAY))
}

/// The same over a shorter way, about to arrive.
fn between(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, None, at_tab(NEAR, 1.5 * UNDER_WAY))
}

/// At rest on another tab than that of the open page.
fn hovered(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, None, at_tab(NEAR, SETTLED))
}

fn held(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let act = at_tab(NEAR, SETTLED);
    show(canvas, variant, None, Act { held: true, ..act })
}

fn settings(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, None, at_corner(1.0))
}

/// The pin that is in, with what a press does now.
fn pinned(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let act = at_corner(0.0);
    show(
        canvas,
        variant,
        None,
        Act {
            pinned: true,
            ..act
        },
    )
}

fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let palette = Palette::high_contrast(&NIGHT_SKY);
    show(canvas, variant, Some(palette), at_tab(NEAR, SETTLED))
}

fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let palette = Palette::high_contrast(&DESERT);
    let act = at_corner(0.0);
    show(
        canvas,
        variant,
        Some(palette),
        Act {
            pinned: true,
            ..act
        },
    )
}
