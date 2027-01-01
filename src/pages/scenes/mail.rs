//! The mail page in every state: a message open, nothing chosen, many
//! messages, none, on its way, and what went wrong.

use super::{Stage, World};
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::mail::Failure;
use crate::pages::PageId;
use crate::pages::mail::State as Standing;
use crate::render::{Canvas, Result};
use crate::theme::Palette;
use crate::theme::gallery::{DESERT, NIGHT_SKY};
use crate::theme::palette::LIGHT;

fn show(canvas: &Canvas<'_>, variant: &Variant, state: State, text: f32) -> Result<()> {
    let world = World::quiet(variant.lang).with_mail(state);
    Stage::show(canvas, variant, PageId::Mail, &world, text)
}

pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 1.0)
}

pub(super) fn empty(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Empty, 1.0)
}

pub(super) fn loading(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Waiting, 1.0)
}

pub(super) fn refused(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Failing, 1.0)
}

pub(super) fn busy(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Busy, 1.0)
}

/// The page as it opens: nothing was chosen yet.
pub(super) fn closed(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    resting(canvas, variant, Standing::Ready)
}

/// The messages of before, and no connection now.
pub(super) fn offline(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    resting(canvas, variant, Standing::Failed(Failure::Unreachable))
}

fn resting(canvas: &Canvas<'_>, variant: &Variant, state: Standing) -> Result<()> {
    let mut world = World::quiet(variant.lang).with_mail(State::Full);
    if let Some(mail) = world.mail.as_mut() {
        mail.open = None;
        mail.state = state;
    }
    Stage::show(canvas, variant, PageId::Mail, &world, 1.0)
}

/// Several accounts: the message says which one it came to.
pub(super) fn accounts(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::quiet(variant.lang).with_mail(State::Full);
    if let Some(mail) = world.mail.as_mut() {
        mail.account = Some("robin@example.com".to_owned());
    }
    Stage::show(canvas, variant, PageId::Mail, &world, 1.0)
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 1.5)
}

pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 2.25)
}

fn themed(canvas: &Canvas<'_>, variant: &Variant, palette: Palette) -> Result<()> {
    let mut world = World::quiet(variant.lang).with_mail(State::Full);
    world.palette = palette;
    Stage::show(canvas, variant, PageId::Mail, &world, 1.0)
}

pub(super) fn light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    themed(canvas, variant, LIGHT)
}

pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    themed(canvas, variant, Palette::high_contrast(&NIGHT_SKY))
}

pub(super) fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    themed(canvas, variant, Palette::high_contrast(&DESERT))
}
