//! The home page in every state: what plays or nothing, a week with or
//! without events, each kind of tile, every widget in a fixed place with
//! something in it and without, words that are too long, large text, and
//! the two contrast themes.

use super::stage::{body_of, ground};
use super::world::minutes;
use super::{Calendars, ClipWorld, Stage, TrayWorld, World};
use crate::calendar::sync::Failure;
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::media::{Control, Controls, Status};
use crate::pages::tray::model::View;
use crate::pages::{Host, PageId};
use crate::render::{Canvas, Result};
use crate::settings::home::Widget;
use crate::shell::ShellGeometry;
use crate::smart::context::Offer;
use crate::theme::Palette;
use crate::theme::gallery::{DESERT, NIGHT_SKY};
use crate::theme::scene::MARGIN;

/// Draws the home page as `world` has it, with text `text` times its
/// usual size.
fn show(canvas: &Canvas<'_>, variant: &Variant, world: &World, text: f32) -> Result<()> {
    Stage::show(canvas, variant, PageId::Home, world, text)
}

/// Music plays, one thing is going on and the next is a while off.
pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::new(variant.lang), 1.0)
}

/// The same moment while the home page is the only page there is: the
/// panel has no switcher.
pub(super) fn alone(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let geometry = ShellGeometry::open(MARGIN);
    let world = World::new(variant.lang);
    ground(canvas, &geometry, &world.palette)?;
    let mut host = Host::new()?;
    host.open(None);
    world.lend(variant.scale.factor(), |cx| {
        host.draw_open(canvas, cx, body_of(&geometry))
    })?;
    Ok(())
}

/// Four minutes before a meeting that can be joined, music paused with
/// no way back to the previous track, and a calendar that could not be
/// refreshed.
pub(super) fn meeting(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let controls: Controls = [Control::Play, Control::Pause, Control::Next]
        .into_iter()
        .collect();
    let mut world = World::before_meeting(variant.lang).with_playback(Status::Paused, controls);
    world.calendars = Calendars::Ready(Some(Failure::Offline));
    show(canvas, variant, &world, 1.0)
}

/// In a call with the camera on, nothing playing, no calendar.
pub(super) fn call(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::quiet(variant.lang)
        .at(minutes(3))
        .with_call(State::Full);
    show(canvas, variant, &world, 1.0)
}

/// A conversion that has just ended, beside the music and a free week.
pub(super) fn job(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::new(variant.lang).with_finished_job(0, false);
    show(canvas, variant, &world, 1.0)
}

/// Files are selected in Explorer, beside the music.
pub(super) fn for_app(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::new(variant.lang).in_front("Verkenner", &[Offer::Convert], 3);
    show(canvas, variant, &world, 1.0)
}

/// A meeting app is in front: two things can be done for it.
pub(super) fn for_meeting_app(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    const OFFERS: &[Offer] = &[Offer::MuteMicrophone, Offer::Mirror];
    let world = World::new(variant.lang).in_front("Zoom", OFFERS, 0);
    show(canvas, variant, &world, 1.0)
}

/// A focus session, music whose picture is still on its way, calendars
/// that load.
pub(super) fn focus(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::new(variant.lang).at(-20_000).with_focus(State::Full);
    world.has_artwork = false;
    world.calendars = Calendars::Loading;
    show(canvas, variant, &world, 1.0)
}

/// Nothing going on at all.
pub(super) fn quiet(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::quiet(variant.lang), 1.0)
}

pub(super) fn quiet_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::quiet(variant.lang), 2.25)
}

/// Lists and a ring in a dark contrast theme.
pub(super) fn lists_contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = filled(variant.lang);
    world.palette = Palette::high_contrast(&NIGHT_SKY);
    fixed(canvas, variant, 2, world, 1.0)
}

/// A calendar without anything in it this week, a paused timer, and a
/// player that only plays and pauses.
pub(super) fn nothing_planned(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let controls: Controls = [Control::Play, Control::Pause].into_iter().collect();
    let mut world = World::quiet(variant.lang)
        .at(0)
        .with_media(State::Full)
        .with_playback(Status::Playing, controls)
        .with_timer(true);
    world.calendars = Calendars::Ready(None);
    show(canvas, variant, &world, 1.0)
}

/// Titles, names and places that are far too long, with a meeting about
/// to start.
pub(super) fn long(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::long(variant.lang), 1.0)
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::long(variant.lang), 1.5)
}

/// The largest text Windows can ask for.
pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::long(variant.lang), 2.25)
}

fn in_contrast(canvas: &Canvas<'_>, variant: &Variant, palette: Palette) -> Result<()> {
    let mut world = World::before_meeting(variant.lang);
    world.palette = palette;
    show(canvas, variant, &world, 1.0)
}

/// A dark contrast theme, with a meeting about to start.
pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    in_contrast(canvas, variant, Palette::high_contrast(&NIGHT_SKY))
}

/// A light contrast theme.
pub(super) fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    in_contrast(canvas, variant, Palette::high_contrast(&DESERT))
}

/// Music, a calendar, a focus session, kept files and a note: more than
/// there is room for.
pub(super) fn full(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = filled(variant.lang).with_focus(State::Full);
    show(canvas, variant, &world, 1.0)
}

/// Only a calendar: the time stands beside it.
pub(super) fn calendar(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::new(variant.lang);
    world.media = None;
    show(canvas, variant, &world, 1.0)
}

/// The strip of days with the rings of open to-dos.
pub(super) fn todos(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = World::new(variant.lang).with_todos();
    world.media = None;
    show(canvas, variant, &world, 1.0)
}

/// Files and a note, but nothing that plays and no calendar.
pub(super) fn in_use(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let mut world = filled(variant.lang);
    world.media = None;
    world.calendars = Calendars::None;
    show(canvas, variant, &world, 1.0)
}

/// What every widget has something to show from.
pub(in crate::pages) fn filled(lang: crate::strings::Lang) -> World {
    World::new(lang)
        .with_notes(State::Full)
        .with_clipboard(ClipWorld::new(lang, State::Full))
        .with_tray(TrayWorld::new(lang, View::Shelf, State::Full))
        .with_system(State::Full)
}

/// Every widget, three by three.
pub(in crate::pages) const THIRDS: [[Widget; 3]; 3] = [
    [Widget::Music, Widget::Calendar, Widget::Now],
    [Widget::Clock, Widget::Focus, Widget::Notes],
    [Widget::Clipboard, Widget::Tray, Widget::Battery],
];

fn fixed(canvas: &Canvas<'_>, variant: &Variant, at: usize, world: World, text: f32) -> Result<()> {
    show(canvas, variant, &world.with_fixed(THIRDS[at]), text)
}

macro_rules! thirds {
    ($($(#[$about:meta])* $name:ident: $at:literal, $world:expr, $text:literal;)*) => {
        $($(#[$about])*
        pub(super) fn $name(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
            fixed(canvas, variant, $at, $world(variant.lang), $text)
        })*
    };
}

thirds! {
    fixed_clock: 1, |lang| filled(lang).with_focus(State::Full), 1.0;
    fixed_lists: 2, filled, 1.0;
    /// The same places with nothing behind them.
    fixed_bare_music: 0, World::quiet, 1.0;
    fixed_bare_clock: 1, World::quiet, 1.0;
    fixed_bare_lists: 2, World::quiet, 1.0;
    fixed_clock_225: 1, |lang| filled(lang).with_focus(State::Full), 2.25;
    fixed_lists_225: 2, filled, 2.25;
}
