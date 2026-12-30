//! The tray page in every state: files, no files, far too many of them,
//! the targets while something is dragged over it, a conversion from
//! choice to result, and a phone that comes for files.

use super::{Stage, TrayWorld, World};
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::geometry::Point;
use crate::pages::tray::PREVIEW;
use crate::pages::tray::model::View;
use crate::pages::{Input, PageId};
use crate::render::{Canvas, Result};
use crate::shelf::payload::Offer;
use crate::strings::{Lang, Text};
use crate::theme::Palette;
use crate::theme::gallery::{DESERT, NIGHT_SKY};
use crate::theme::scene::MARGIN;
use crate::theme::shell::{OPEN_HEIGHT, OPEN_WIDTH};

fn world(lang: Lang, view: View, state: State) -> World {
    World::quiet(lang).with_tray(TrayWorld::new(lang, view, state))
}

fn show(canvas: &Canvas<'_>, variant: &Variant, view: View, state: State) -> Result<()> {
    let world = world(variant.lang, view, state);
    Stage::show(canvas, variant, PageId::Tray, &world, 1.0)
}

/// Seven files, two of them chosen, one that is gone.
pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Shelf, State::Full)
}

/// Few enough files for one row of large pictures.
pub(super) fn few(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let tray = TrayWorld::new(variant.lang, View::Shelf, State::Full).few();
    let world = World::quiet(variant.lang).with_tray(tray);
    Stage::show(canvas, variant, PageId::Tray, &world, 1.0)
}

pub(super) fn empty(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Shelf, State::Empty)
}

/// The list could not be read.
pub(super) fn failed(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Shelf, State::Failing)
}

/// Forty files with names that do not fit.
pub(super) fn busy(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Shelf, State::Busy)
}

/// One file shown large.
pub(super) fn preview(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let tray = TrayWorld::new(variant.lang, View::Shelf, State::Full).one_chosen();
    let mut world = World::quiet(variant.lang).with_tray(tray);
    let mut stage = Stage::new(canvas, variant, PageId::Tray)?;
    stage.draw(&world)?;
    stage.act(&world, |host, cx| {
        let button = host.kit().frame().get(PREVIEW).map(|button| button.rect);
        if let Some(at) = button.map(|rect| rect.center()) {
            let (shift, ctrl) = (false, false);
            host.input(Input::Down { at, shift, ctrl }, cx);
            host.input(Input::Up(at), cx);
            host.input(Input::Leave, cx);
        }
    });
    stage.draw(&world)?;
    world.wait(1.0);
    stage.draw(&world)
}

/// Files over the page: over none of the targets, or over the middle one.
fn dragging(canvas: &Canvas<'_>, variant: &Variant, over: bool) -> Result<()> {
    let mut world = world(variant.lang, View::Shelf, State::Full);
    let offer = Offer::Files(vec![r"C:\sample.png".into()]);
    let at = if over {
        Point::new(MARGIN + OPEN_WIDTH / 2.0, OPEN_HEIGHT / 2.0)
    } else {
        Point::new(MARGIN, 0.0)
    };
    let mut stage = Stage::new(canvas, variant, PageId::Tray)?;
    stage.draw(&world)?;
    stage.act(&world, |host, cx| {
        host.drag_over(&offer, at, cx);
    });
    for _ in 0..2 {
        stage.draw(&world)?;
        world.wait(1.0);
    }
    stage.draw(&world)
}

pub(super) fn targets(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    dragging(canvas, variant, false)
}

pub(super) fn target_over(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    dragging(canvas, variant, true)
}

/// Three pictures, and what they can become.
pub(super) fn convert(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Convert, State::Full)
}

pub(super) fn converting(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Convert, State::Waiting)
}

/// Other files were dropped to convert in the meantime.
pub(super) fn convert_busy(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let tray = TrayWorld::with_problem(variant.lang, View::Convert, Text::ConvertStillBusy);
    let world = World::quiet(variant.lang).with_tray(tray);
    Stage::show(canvas, variant, PageId::Tray, &world, 1.0)
}

/// A folder was among the files for the phone.
pub(super) fn phone_folders(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let tray = TrayWorld::with_problem(variant.lang, View::Phone, Text::PhoneNoFolders);
    let world = World::quiet(variant.lang).with_tray(tray);
    Stage::show(canvas, variant, PageId::Tray, &world, 1.0)
}

/// Twenty-four files were made.
pub(super) fn converted(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Convert, State::Busy)
}

/// A PDF that turned out to be damaged.
pub(super) fn convert_failed(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Convert, State::Failing)
}

/// A document on a PC without Office.
pub(super) fn convert_lacking(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let tray = TrayWorld::without_office(variant.lang);
    let world = World::quiet(variant.lang).with_tray(tray);
    Stage::show(canvas, variant, PageId::Tray, &world, 1.0)
}

/// Sharing stopped by itself.
pub(super) fn phone_ended(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut tray = TrayWorld::new(variant.lang, View::Phone, State::Full).no_traffic();
    tray.ended = true;
    let world = World::quiet(variant.lang).with_tray(tray);
    Stage::show(canvas, variant, PageId::Tray, &world, 1.0)
}

/// Files that went both ways.
pub(super) fn phone(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Phone, State::Full)
}

pub(super) fn phone_waiting(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Phone, State::Empty)
}

pub(super) fn phone_failed(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, View::Phone, State::Failing)
}

/// One of the views with text `text` times its usual size.
fn large(canvas: &Canvas<'_>, variant: &Variant, view: View, text: f32) -> Result<()> {
    let world = world(variant.lang, view, State::Full);
    Stage::show(canvas, variant, PageId::Tray, &world, text)
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    large(canvas, variant, View::Shelf, 1.5)
}

pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    large(canvas, variant, View::Shelf, 2.25)
}

pub(super) fn convert_text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    large(canvas, variant, View::Convert, 2.25)
}

pub(super) fn phone_text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    large(canvas, variant, View::Phone, 2.25)
}

fn in_contrast(canvas: &Canvas<'_>, variant: &Variant, view: View, palette: Palette) -> Result<()> {
    let mut world = world(variant.lang, view, State::Full);
    world.palette = palette;
    Stage::show(canvas, variant, PageId::Tray, &world, 1.0)
}

pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let palette = Palette::high_contrast(&NIGHT_SKY);
    in_contrast(canvas, variant, View::Shelf, palette)
}

pub(super) fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let palette = Palette::high_contrast(&DESERT);
    in_contrast(canvas, variant, View::Convert, palette)
}
