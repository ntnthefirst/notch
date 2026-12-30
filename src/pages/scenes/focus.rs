//! The focus and system page in both views: every state, words that are
//! too long, large text and a contrast theme.

use super::{Stage, World};
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::geometry::Point;
use crate::pages::focus::{Apps, ids};
use crate::pages::{Input, PageId, Typing};
use crate::render::{Canvas, Result};
use crate::strings::Lang;
use crate::theme::Palette;
use crate::theme::gallery::NIGHT_SKY;
use crate::ui::Id;

/// A session that runs, with the timer for the tea beside it.
fn running(lang: Lang) -> World {
    World::quiet(lang)
        .at(0)
        .with_focus(State::Full)
        .with_timer(false)
}

fn show(canvas: &Canvas<'_>, variant: &Variant, world: &World, text: f32) -> Result<()> {
    Stage::show(canvas, variant, PageId::Focus, world, text)
}

pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &running(variant.lang), 1.0)
}

pub(super) fn idle(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::quiet(variant.lang).at(0), 1.0)
}

pub(super) fn paused(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::quiet(variant.lang)
        .at(0)
        .with_focus(State::Waiting)
        .with_timer(true);
    show(canvas, variant, &world, 1.0)
}

/// A distracting app has been in front for a while.
pub(super) fn nudge(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = running(variant.lang).with_nudge();
    show(canvas, variant, &world, 1.0)
}

pub(super) fn summary(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::quiet(variant.lang).at(0).with_summary();
    show(canvas, variant, &world, 1.0)
}

fn click(stage: &mut Stage<'_>, world: &World, id: Id) {
    let found = stage.host.kit().frame().get(id);
    let at = found.map_or(Point::new(0.0, 0.0), |element| element.rect.center());
    stage.act(world, |host, cx| {
        let down = Input::Down {
            at,
            shift: false,
            ctrl: false,
        };
        host.input(down, cx);
        host.input(Input::Up(at), cx);
    });
}

/// The system view of `world`, with `typed` in the search field.
fn view(
    canvas: &Canvas<'_>,
    variant: &Variant,
    mut world: World,
    text: f32,
    typed: &str,
) -> Result<()> {
    let mut stage = Stage::new(canvas, variant, PageId::Focus)?;
    stage.host.set_text_scale(text);
    stage.draw(&world)?;
    click(&mut stage, &world, ids::SYSTEM_TAB);
    stage.draw(&world)?;
    if !typed.is_empty() {
        click(&mut stage, &world, ids::SEARCH);
        stage.draw(&world)?;
        stage.act(&world, |host, cx| {
            for typed in typed.chars() {
                host.input(Input::Text(Typing::Char(typed)), cx);
            }
        });
    }
    stage.draw(&world)?;
    world.wait(1.0);
    stage.draw(&world)
}

fn with(lang: Lang, state: State) -> World {
    World::quiet(lang).at(0).with_system(state)
}

fn typed(lang: Lang) -> &'static str {
    match lang {
        Lang::Nl => "kl",
        Lang::En => "ca",
    }
}

pub(super) fn system(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = with(variant.lang, State::Full);
    view(canvas, variant, world, 1.0, typed(variant.lang))
}

/// A desktop PC without sound, dimmable screens, apps or anything to do.
pub(super) fn system_empty(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = with(variant.lang, State::Empty);
    world.sound = None;
    view(canvas, variant, world, 1.0, "")
}

pub(super) fn system_loading(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = with(variant.lang, State::Full);
    if let Some(board) = world.system.as_mut() {
        board.apps = Apps::Loading;
    }
    view(canvas, variant, world, 1.0, "")
}

pub(super) fn system_failed(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    view(canvas, variant, with(variant.lang, State::Failing), 1.0, "")
}

pub(super) fn system_long(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    view(canvas, variant, with(variant.lang, State::Busy), 1.0, "")
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = running(variant.lang).with_nudge();
    show(canvas, variant, &world, 1.5)
}

pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = running(variant.lang).with_nudge();
    show(canvas, variant, &world, 2.25)
}

pub(super) fn system_text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    view(canvas, variant, with(variant.lang, State::Busy), 1.5, "")
}

pub(super) fn system_text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    view(
        canvas,
        variant,
        with(variant.lang, State::Failing),
        2.25,
        "",
    )
}

fn contrasting(mut world: World) -> World {
    world.palette = Palette::high_contrast(&NIGHT_SKY);
    world
}

pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &contrasting(running(variant.lang)), 1.0)
}

pub(super) fn system_contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = contrasting(with(variant.lang, State::Full));
    view(canvas, variant, world, 1.0, "")
}
