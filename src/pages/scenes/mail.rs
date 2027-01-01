//! The mail page in every state: a message open, nothing chosen, many
//! messages, none, on its way, and what went wrong.

use super::{OPEN, Stage, World};
use crate::dev::sample::State;
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::mail::Failure;
use crate::pages::PageId;
use crate::pages::mail::State as Standing;
use crate::render::{Canvas, Result};
use crate::theme::Palette;
use crate::theme::gallery::{DESERT, NIGHT_SKY};
use crate::theme::palette::LIGHT;

pub const SCENES: &[Scene] = &[
    Scene::new("mail", OPEN, Axes::LANG, usual),
    Scene::new("mail-closed", OPEN, Axes::LANG, closed),
    Scene::new("mail-accounts", OPEN, Axes::LANG, accounts),
    Scene::new("mail-busy", OPEN, Axes::LANG, busy),
    Scene::new("mail-empty", OPEN, Axes::LANG, empty),
    Scene::new("mail-loading", OPEN, Axes::LANG, loading),
    Scene::new("mail-refused", OPEN, Axes::LANG, refused),
    Scene::new("mail-offline", OPEN, Axes::LANG, offline),
    Scene::new("mail-text-150", OPEN, Axes::LANG, text_150),
    Scene::new("mail-text-225", OPEN, Axes::LANG, text_225),
    Scene::new("mail-light", OPEN, Axes::LANG, light),
    Scene::new("mail-contrast", OPEN, Axes::LANG, contrast),
    Scene::new("mail-contrast-light", OPEN, Axes::LANG, contrast_light),
];

fn show(canvas: &Canvas<'_>, variant: &Variant, state: State, text: f32) -> Result<()> {
    let world = World::quiet(variant.lang).with_mail(state);
    Stage::show(canvas, variant, PageId::Mail, &world, text)
}

fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 1.0)
}

fn empty(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Empty, 1.0)
}

fn loading(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Waiting, 1.0)
}

fn refused(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Failing, 1.0)
}

fn busy(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Busy, 1.0)
}

/// The page as it opens: nothing was chosen yet.
fn closed(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    resting(canvas, variant, Standing::Ready)
}

/// The messages of before, and no connection now.
fn offline(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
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
fn accounts(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::quiet(variant.lang).with_mail(State::Full);
    if let Some(mail) = world.mail.as_mut() {
        mail.account = Some("robin@example.com".to_owned());
    }
    Stage::show(canvas, variant, PageId::Mail, &world, 1.0)
}

fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 1.5)
}

fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 2.25)
}

fn themed(canvas: &Canvas<'_>, variant: &Variant, palette: Palette) -> Result<()> {
    let mut world = World::quiet(variant.lang).with_mail(State::Full);
    world.palette = palette;
    Stage::show(canvas, variant, PageId::Mail, &world, 1.0)
}

fn light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    themed(canvas, variant, LIGHT)
}

fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    themed(canvas, variant, Palette::high_contrast(&NIGHT_SKY))
}

fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    themed(canvas, variant, Palette::high_contrast(&DESERT))
}
