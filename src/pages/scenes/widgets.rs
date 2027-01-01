//! The widgets page in every state: the cards that come with the app and
//! two of the user's, a source that fails, nothing yet, the gallery and
//! its form, large text, and the two contrast themes.

use super::{Stage, World};
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::pages::{Input, PageId};
use crate::render::{Canvas, Result};
use crate::theme::Palette;
use crate::theme::gallery::{DESERT, NIGHT_SKY};
use crate::ui::Id;

const PAGE: Id = Id::new("widgets");

fn world(variant: &Variant, state: State) -> World {
    World::new(variant.lang).with_widgets(state)
}

fn show(canvas: &Canvas<'_>, variant: &Variant, world: &World, text: f32) -> Result<()> {
    Stage::show(canvas, variant, PageId::Widgets, world, text)
}

/// Draws the page, clicks each of `elements` in turn and draws what came
/// of it.
fn after(
    canvas: &Canvas<'_>,
    variant: &Variant,
    world: &World,
    text: f32,
    elements: &[Id],
) -> Result<()> {
    let mut stage = Stage::new(canvas, variant, PageId::Widgets)?;
    stage.host.set_text_scale(text);
    stage.draw(world)?;
    for element in elements {
        let found = stage.host.kit().frame().get(*element);
        let Some(at) = found.map(|element| element.rect.center()) else {
            break;
        };
        stage.act(world, |host, cx| {
            host.input(
                Input::Down {
                    at,
                    shift: false,
                    ctrl: false,
                },
                cx,
            );
            host.input(Input::Up(at), cx);
            // The pointer moves off, so no tooltip stays behind.
            host.input(Input::Leave, cx);
        });
        stage.draw(world)?;
    }
    Ok(())
}

pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &world(variant, State::Full), 1.0)
}

pub(super) fn second(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = world(variant, State::Full);
    after(canvas, variant, &world, 1.0, &[PAGE.child("next")])
}

/// The two widgets of the user's own, after the ones of the app.
pub(super) fn own(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = world(variant, State::Busy);
    let next = PAGE.child("next");
    after(canvas, variant, &world, 1.0, &[next, next, next])
}

pub(super) fn failed(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &world(variant, State::Failing), 1.0)
}

/// The file that is not a widget, on the last screen.
pub(super) fn broken(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = world(variant, State::Failing);
    let next = PAGE.child("next");
    after(canvas, variant, &world, 1.0, &[next, next, next])
}

pub(super) fn waiting(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &world(variant, State::Waiting), 1.0)
}

pub(super) fn empty(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &world(variant, State::Empty), 1.0)
}

pub(super) fn gallery(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = world(variant, State::Full);
    after(canvas, variant, &world, 1.0, &[PAGE.child("gallery")])
}

pub(super) fn gallery_empty(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = world(variant, State::Empty);
    after(canvas, variant, &world, 1.0, &[PAGE.child("pick")])
}

pub(super) fn gallery_large(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = world(variant, State::Empty);
    after(canvas, variant, &world, 2.25, &[PAGE.child("pick")])
}

/// Taking widgets away, with one waiting for its second press.
pub(super) fn removing(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    removal(canvas, variant, 1.0)
}

pub(super) fn removing_large(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    removal(canvas, variant, 2.25)
}

fn removal(canvas: &Canvas<'_>, variant: &Variant, text: f32) -> Result<()> {
    let world = world(variant, State::Full);
    let sure = PAGE.child("remove").child("system-health.json");
    let gallery = [PAGE.child("gallery"), PAGE.child("tidy"), sure];
    after(canvas, variant, &world, text, &gallery)
}

pub(super) fn form(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = world(variant, State::Empty);
    let weather = PAGE.child("tile").child("weather");
    after(canvas, variant, &world, 1.0, &[PAGE.child("pick"), weather])
}

pub(super) fn form_large(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = world(variant, State::Empty);
    let weather = PAGE.child("tile").child("weather");
    after(
        canvas,
        variant,
        &world,
        2.25,
        &[PAGE.child("pick"), weather],
    )
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &world(variant, State::Busy), 1.5)
}

pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &world(variant, State::Failing), 2.25)
}

fn themed(canvas: &Canvas<'_>, variant: &Variant, palette: Palette) -> Result<()> {
    let mut world = world(variant, State::Full);
    world.palette = palette;
    show(canvas, variant, &world, 1.0)
}

pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    themed(canvas, variant, Palette::high_contrast(&NIGHT_SKY))
}

pub(super) fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    themed(canvas, variant, Palette::high_contrast(&DESERT))
}
