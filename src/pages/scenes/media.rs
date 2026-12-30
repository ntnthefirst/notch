//! The media page in every state: music with everything its player
//! allows, a video in a browser, the live picture, players that say
//! little, nothing at all, what goes wrong, large text, and the two
//! contrast themes.

use super::world::LiveSample;
use super::{Stage, World};
use crate::dev::sample::State;
use crate::dev::scenes::Variant;
use crate::geometry::{Point, Rect};
use crate::live_view::{View, size_of};
use crate::media::{Control, Controls, SessionId, Status};
use crate::pages::PageId;
use crate::render::{Canvas, Result};
use crate::strings::{Lang, Text};
use crate::theme::Palette;
use crate::theme::gallery::{DESERT, NIGHT_SKY};
use crate::theme::media_page::{ARTWORK, LIVE_WIDTH};

fn show(canvas: &Canvas<'_>, variant: &Variant, world: &World, text: f32) -> Result<()> {
    Stage::show(canvas, variant, PageId::Media, world, text)
}

/// Music, as on most days.
pub fn music(lang: Lang) -> World {
    World::new(lang).with_spectrum()
}

/// Titles and names that are far too long, and more players than fit.
pub fn wordy(lang: Lang) -> World {
    World::long(lang).with_spectrum()
}

/// Every control there is, on the song.
pub fn everything(lang: Lang) -> World {
    let all: Controls = Control::ALL.into_iter().collect();
    music(lang).with_playback(Status::Playing, all)
}

/// The talk in the browser, chosen by the user, with its window in sight.
pub fn video(lang: Lang) -> World {
    let mut world = World::new(lang);
    if let Some(sample) = world.media.as_mut() {
        sample.media.choose(SessionId(2));
    }
    world.live = LiveSample::Offered;
    world
}

/// The same talk, live and a little closer.
pub fn live(lang: Lang) -> World {
    let frame = Rect::new(0.0, 0.0, LIVE_WIDTH, ARTWORK);
    let closer = View::WHOLE.zoomed(
        1.5,
        Point::new(LIVE_WIDTH / 2.0, 40.0),
        size_of(LiveSample::SOURCE),
        frame,
    );
    let mut world = video(lang);
    world.live = LiveSample::Shown(closer);
    world
}

/// A window that is minimised, and a player that did not listen.
pub fn trouble(lang: Lang) -> World {
    let mut world = video(lang);
    world.live = LiveSample::Failed(Text::LiveMinimized.get(lang).to_owned());
    world.trouble = Some(Text::MediaRefused.get(lang).to_owned());
    world
}

/// Nothing to see and nothing to hear.
pub fn blind(lang: Lang) -> World {
    let mut world = World::quiet(lang);
    world.trouble = Some(Text::MediaUnavailable.with_code(lang, Some(-2_147_467_259)));
    world.blind = true;
    world.sound = None;
    world.output = None;
    world
}

/// A player that only plays and pauses and has not sent its picture.
pub fn little(lang: Lang) -> World {
    let controls: Controls = [Control::Play, Control::Pause].into_iter().collect();
    let mut world = World::new(lang).with_playback(Status::Paused, controls);
    world.has_artwork = false;
    if let Some(sound) = world.sound.as_mut() {
        sound.muted = true;
    }
    world
}

pub(super) fn usual(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &music(variant.lang), 1.0)
}

pub(super) fn all_controls(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &everything(variant.lang), 1.0)
}

pub(super) fn in_browser(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &video(variant.lang), 1.0)
}

/// Windows lays its picture over the frame; here the frame is empty.
pub(super) fn watching(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &live(variant.lang), 1.0)
}

pub(super) fn failing(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &trouble(variant.lang), 1.0)
}

pub(super) fn unseen(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &blind(variant.lang), 1.0)
}

pub(super) fn sparse(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &little(variant.lang), 1.0)
}

pub(super) fn nothing(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &World::quiet(variant.lang), 1.0)
}

pub(super) fn waiting(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let world = World::quiet(variant.lang).with_media(State::Waiting);
    show(canvas, variant, &world, 1.0)
}

pub(super) fn long(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &wordy(variant.lang), 1.0)
}

pub(super) fn text_150(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &wordy(variant.lang), 1.5)
}

/// The largest text Windows can ask for.
pub(super) fn text_225(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    show(canvas, variant, &wordy(variant.lang), 2.25)
}

fn in_contrast(canvas: &Canvas<'_>, variant: &Variant, palette: Palette) -> Result<()> {
    let mut world = everything(variant.lang);
    world.live = LiveSample::Offered;
    world.palette = palette;
    show(canvas, variant, &world, 1.0)
}

pub(super) fn contrast(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    in_contrast(canvas, variant, Palette::high_contrast(&NIGHT_SKY))
}

pub(super) fn contrast_light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    in_contrast(canvas, variant, Palette::high_contrast(&DESERT))
}
