//! The clipboard page in every state: an ordinary day, nothing copied,
//! paused, searching, and the chosen item of every kind that shows itself
//! in its own way.

use super::{ClipWorld, Stage, World};
use crate::clipboard::item::Kind;
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::pages::{Input, PageId, Typing};
use crate::render::{Canvas, Result};
use crate::strings::Lang;
use crate::theme::Palette;
use crate::ui::{Key, Stroke};

fn world(lang: Lang, state: State) -> World {
    World::quiet(lang)
        .at(0)
        .with_clipboard(ClipWorld::new(lang, state))
}

fn show(canvas: &Canvas<'_>, variant: &Variant, state: State, text: f32) -> Result<()> {
    let world = world(variant.lang, state);
    Stage::show(canvas, variant, PageId::Clipboard, &world, text)
}

/// A page the user typed `typed` on, and then pressed Down `down` times.
fn after(
    canvas: &Canvas<'_>,
    variant: &Variant,
    mut world: World,
    typed: &str,
    down: usize,
) -> Result<()> {
    let mut stage = Stage::new(canvas, variant, PageId::Clipboard)?;
    stage.draw(&world)?;
    stage.act(&world, |host, cx| {
        for c in typed.chars() {
            host.input(Input::Text(Typing::Char(c)), cx);
        }
    });
    for _ in 0..down {
        stage.draw(&world)?;
        stage.act(&world, |host, cx| {
            host.input(Input::Key(Stroke::new(Key::Down)), cx);
        });
    }
    stage.draw(&world)?;
    world.wait(1.0);
    stage.draw(&world)
}

/// The first item of `kind` chosen.
fn chosen(canvas: &Canvas<'_>, variant: &Variant, kind: Kind) -> Result<()> {
    let world = world(variant.lang, State::Full);
    let items = world.clipboard.as_ref();
    let at = items.and_then(|clip| {
        let mut items = clip.sample.history.items().iter();
        items.position(|item| item.kind() == kind)
    });
    after(canvas, variant, world, "", at.unwrap_or(0))
}

pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 1.0)
}

pub(super) fn empty(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Empty, 1.0)
}

pub(super) fn paused(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = world(variant.lang, State::Full);
    if let Some(clip) = world.clipboard.as_mut() {
        clip.paused = true;
    }
    Stage::show(canvas, variant, PageId::Clipboard, &world, 1.0)
}

pub(super) fn failed(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Failing, 1.0)
}

pub(super) fn busy(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Busy, 1.0)
}

pub(super) fn searching(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    after(canvas, variant, world(variant.lang, State::Full), "o", 0)
}

pub(super) fn nothing_found(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    after(canvas, variant, world(variant.lang, State::Full), "qqqq", 0)
}

/// The pictures are not decoded yet.
pub(super) fn waiting(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Waiting, 1.0)
}

pub(super) fn picture(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    chosen(canvas, variant, Kind::Image)
}

pub(super) fn link(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    chosen(canvas, variant, Kind::Link)
}

pub(super) fn colour(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    chosen(canvas, variant, Kind::Colour)
}

pub(super) fn sum(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    chosen(canvas, variant, Kind::Calculation)
}

pub(super) fn date(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    chosen(canvas, variant, Kind::DateTime)
}

pub(super) fn files(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    chosen(canvas, variant, Kind::Files)
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Busy, 1.5)
}

pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, State::Full, 2.25)
}

pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = world(variant.lang, State::Full);
    world.palette = Palette::high_contrast(&crate::theme::gallery::NIGHT_SKY);
    Stage::show(canvas, variant, PageId::Clipboard, &world, 1.0)
}

pub(super) fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = world(variant.lang, State::Full);
    world.palette = Palette::high_contrast(&crate::theme::gallery::DESERT);
    Stage::show(canvas, variant, PageId::Clipboard, &world, 1.0)
}
