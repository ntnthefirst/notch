//! The band along the top of the open panel: the bubble of the page
//! switcher on its way, held down and in a contrast theme, and the two
//! buttons in the corner.

use super::panel::tab_center;
use super::{OPEN, Stage, World};
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::Point;
use crate::pages::{Input, PageId};
use crate::render::{Canvas, Result};
use crate::settings::appearance::Bubble;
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
    Scene::new("bar-blue", OPEN, Axes::NONE, blue),
    Scene::new("bar-glass", OPEN, Axes::NONE, glass),
    Scene::new("bar-held", OPEN, Axes::NONE, held),
    Scene::new("bar-settings", OPEN, Axes::LANG, settings),
    Scene::new("bar-newer", OPEN, Axes::LANG, newer),
    Scene::new("bar-newer-rest", OPEN, Axes::NONE, newer_at_rest),
    Scene::new("bar-newer-contrast", OPEN, Axes::NONE, newer_in_contrast),
    Scene::new("bar-pinned", OPEN, Axes::LANG, pinned),
    Scene::new("bar-contrast", OPEN, Axes::NONE, contrast),
    Scene::new("bar-contrast-light", OPEN, Axes::NONE, contrast_light),
];

/// The tabs the pointer comes to: the next but one, and the last one of
/// the pages that show here.
const NEAR: usize = 2;
const FAR: usize = 4;

/// Where the pointer goes.
#[derive(Clone, Copy)]
enum Goal {
    Tab(usize),
    /// One of the two buttons, counted from the right.
    Corner(u8),
}

impl Goal {
    /// Where that is while `count` pages show.
    fn place(self, count: usize) -> Point {
        match self {
            Self::Tab(index) => tab_center(index, count),
            Self::Corner(from_right) => {
                let right = MARGIN + OPEN_WIDTH - CORNER_INSET - TAB / 2.0;
                Point::new(right - f32::from(from_right) * TAB_STEP, BAND / 2.0)
            }
        }
    }
}

/// What the pointer does before the picture is taken.
struct Act {
    /// Where it goes, and whether the button goes down there.
    to: Goal,
    held: bool,
    /// How long after that the picture is taken.
    after: f64,
    pinned: bool,
    /// There is a newer version of Notch.
    newer: bool,
    bubble: Bubble,
}

/// The home page, a while after the panel opened, with what the user does
/// there.
fn show(canvas: &Canvas<'_>, variant: &Variant, palette: Option<Palette>, act: Act) -> Result<()> {
    let mut world = World::new(variant.lang);
    if let Some(palette) = palette {
        world.palette = palette;
    }
    world.newer_version = act.newer;
    let mut stage = Stage::new(canvas, variant, PageId::Home)?;
    if act.pinned {
        stage.host.set_pinned(Mode::AlwaysVisible);
    }
    stage.host.set_bubble(act.bubble);
    stage.draw(&world)?;
    world.wait(SETTLED);
    stage.act(&world, |host, cx| {
        let to = act.to.place(host.pages().len());
        host.input(Input::Move(to), cx);
        if act.held {
            let down = Input::Down {
                at: to,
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
        to: Goal::Tab(index),
        held: false,
        after,
        pinned: false,
        newer: false,
        bubble: Bubble::White,
    }
}

/// The pointer at rest on one of the two buttons, counted from the right.
fn at_corner(from_right: u8) -> Act {
    Act {
        to: Goal::Corner(from_right),
        held: false,
        after: SETTLED,
        pinned: false,
        newer: false,
        bubble: Bubble::White,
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
pub(super) fn hovered(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, None, at_tab(NEAR, SETTLED))
}

pub(super) fn blue(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    filled(canvas, variant, Bubble::Blue)
}

pub(super) fn glass(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    filled(canvas, variant, Bubble::Glass)
}

fn filled(canvas: &Canvas<'_>, variant: &Variant, bubble: Bubble) -> Result<()> {
    let act = at_tab(NEAR, SETTLED);
    show(canvas, variant, None, Act { bubble, ..act })
}

fn held(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let act = at_tab(NEAR, SETTLED);
    show(canvas, variant, None, Act { held: true, ..act })
}

fn settings(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, None, at_corner(1))
}

/// A dot on the gear: there is a newer version of Notch.
fn newer(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    marked(canvas, variant, None, at_corner(1))
}

fn newer_at_rest(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    marked(canvas, variant, None, at_tab(NEAR, SETTLED))
}

fn newer_in_contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let palette = Palette::high_contrast(&NIGHT_SKY);
    marked(canvas, variant, Some(palette), at_corner(1))
}

fn marked(
    canvas: &Canvas<'_>,
    variant: &Variant,
    palette: Option<Palette>,
    act: Act,
) -> Result<()> {
    show(canvas, variant, palette, Act { newer: true, ..act })
}

/// The pin that is in, with what a press does now.
pub(super) fn pinned(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let act = at_corner(0);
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
    let act = at_corner(0);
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
