//! The calls page in every state: a call, none, the mirror, what fails,
//! large text and a contrast theme.

use super::world::minutes;
use super::{Stage, World};
use crate::calls::NotRaised;
use crate::calls::mirror::CameraError;
use crate::calls::port::Unread;
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::pages::calls::{CallTrouble, MIRROR_BUTTON};
use crate::pages::{Input, PageId};
use crate::render::{Canvas, Result};
use crate::theme::Palette;
use crate::theme::gallery::NIGHT_SKY;

/// The code Windows gives for "no access".
const REFUSED: i32 = 0x8007_0005_u32 as i32;

/// A call that was just joined, with the camera on.
fn in_call(variant: &Variant) -> World {
    World::quiet(variant.lang)
        .at(minutes(3))
        .with_call(State::Full)
}

fn show(canvas: &Canvas<'_>, variant: &Variant, world: &World, text: f32) -> Result<()> {
    Stage::show(canvas, variant, PageId::Calls, world, text)
}

/// The panel after a click on the button of the mirror.
fn show_mirror(canvas: &Canvas<'_>, variant: &Variant, world: &World) -> Result<()> {
    let mut stage = Stage::new(canvas, variant, PageId::Calls)?;
    stage.draw(world)?;
    stage.act(world, |host, cx| {
        let Some(at) = host
            .kit()
            .frame()
            .get(MIRROR_BUTTON)
            .map(|button| button.rect.center())
        else {
            return;
        };
        host.input(
            Input::Down {
                at,
                shift: false,
                ctrl: false,
            },
            cx,
        );
        host.input(Input::Up(at), cx);
        host.input(Input::Leave, cx);
    });
    stage.draw(world)
}

pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &in_call(variant), 1.0)
}

pub(super) fn none(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::quiet(variant.lang), 1.0)
}

/// Before a meeting: looking at yourself, muted.
pub(super) fn mirror(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::quiet(variant.lang).with_mirror();
    world.microphone = Some(true);
    show_mirror(canvas, variant, &world)
}

pub(super) fn no_camera(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::quiet(variant.lang);
    world.camera_trouble = Some(CameraError::Denied);
    world.microphone = None;
    show_mirror(canvas, variant, &world)
}

/// Whether there is a call cannot be told.
pub(super) fn unread(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::quiet(variant.lang);
    world.call_trouble = Some(CallTrouble::Unread(Unread(REFUSED)));
    show(canvas, variant, &world, 1.0)
}

/// A muted microphone and a window that would not come in front.
pub(super) fn failed(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = in_call(variant);
    world.microphone = Some(true);
    world.call_trouble = Some(CallTrouble::Raise(NotRaised::Refused));
    show(canvas, variant, &world, 1.0)
}

/// A call of hours in a browser, without its camera.
fn long_call(variant: &Variant) -> World {
    let mut world = World::quiet(variant.lang)
        .at(minutes(3))
        .with_call(State::Busy);
    world.call_trouble = Some(CallTrouble::Raise(NotRaised::Gone));
    world
}

pub(super) fn long(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &long_call(variant), 1.0)
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &long_call(variant), 1.5)
}

pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &long_call(variant), 2.25)
}

pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = in_call(variant);
    world.palette = Palette::high_contrast(&NIGHT_SKY);
    show(canvas, variant, &world, 1.0)
}
