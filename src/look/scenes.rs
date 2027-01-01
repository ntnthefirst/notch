//! The glass look over a few wallpapers, for the dev renderer.

use super::wall::{Wall, blurred};
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::{Point, Rect, Size};
use crate::motion::Pace;
use crate::pages::scenes::{OPEN, World, shelf};
use crate::pages::{Host, PageId};
use crate::panel::morph::Morph;
use crate::platform::bitmap::Pixels;
use crate::render::{Canvas, Figure, Group, Painter, Result};
use crate::reveal;
use crate::shelf::targets::Target;
use crate::shell::{self, ShellGeometry, outline};
use crate::theme::Palette;
use crate::theme::gallery::PAD;
use crate::theme::glass::{FUSE, GLASS, GLASS_LIGHT};
use crate::theme::kit::{CONTROL, RADIUS_CARD, SPACE};
use crate::theme::palette::DARK;
use crate::theme::scene::{BLUR_REACH, MARGIN, OPENING_AT};
use crate::theme::shelf::TARGET_GAP;
use crate::theme::typography::TITLE;
use crate::ui::layout::{self, Track};
use crate::ui::{Button, Env, Id, Kit, Label};

pub const SCENES: &[Scene] = &[
    Scene::new("glass-light", OPEN, Axes::NONE, light),
    Scene::new("glass-dark", OPEN, Axes::NONE, dark),
    Scene::new("glass-busy", OPEN, Axes::NONE, busy),
    Scene::new("glass-vivid", OPEN, Axes::NONE, vivid),
    Scene::new("glass-media", OPEN, Axes::NONE, media),
    Scene::new("glass-cards", OPEN, Axes::NONE, cards),
    Scene::new("glass-solid", OPEN, Axes::NONE, solid),
    Scene::new("glass-opening", OPEN, Axes::NONE, opening),
    Scene::new("light-glass", OPEN, Axes::NONE, |canvas, variant| {
        page(canvas, variant, Wall::Light, GLASS_LIGHT, PageId::Home)
    }),
    Scene::new("light-glass-dark", OPEN, Axes::NONE, |canvas, variant| {
        page(canvas, variant, Wall::Dark, GLASS_LIGHT, PageId::Home)
    }),
    Scene::new("light-glass-busy", OPEN, Axes::NONE, |canvas, variant| {
        page(canvas, variant, Wall::Busy, GLASS_LIGHT, PageId::Calendar)
    }),
    Scene::new("light-glass-vivid", OPEN, Axes::NONE, |canvas, variant| {
        page(canvas, variant, Wall::Vivid, GLASS_LIGHT, PageId::Media)
    }),
];

fn light(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    page(canvas, variant, Wall::Light, GLASS, PageId::Home)
}

fn dark(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    page(canvas, variant, Wall::Dark, GLASS, PageId::Home)
}

fn busy(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    page(canvas, variant, Wall::Busy, GLASS, PageId::Home)
}

fn vivid(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    page(canvas, variant, Wall::Vivid, GLASS, PageId::Calendar)
}

fn media(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    page(canvas, variant, Wall::Light, GLASS, PageId::Media)
}

/// The drop targets as they can look: large cards with a button on each.
fn cards(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let geometry = ShellGeometry::open(MARGIN);
    ground(canvas, Wall::Vivid, &GLASS, &geometry)?;
    let env = Env {
        palette: &GLASS,
        ..Env::dark(variant.scale.factor(), 0.0)
    };
    let body = Rect::new(geometry.left, FUSE, geometry.width, geometry.height - FUSE);
    let room = body.grown(-PAD);
    let mut kit = Kit::new()?;
    kit.paint(canvas, &env, |ui| {
        let places = layout::row(room, TARGET_GAP, [Track::Flex(1.0); 3]);
        for (index, (target, place)) in Target::ALL.into_iter().zip(places).enumerate() {
            ui.card(place, RADIUS_CARD);
            let name = target.title().get(variant.lang);
            let (words, press) = place.grown(-SPACE).split_bottom(CONTROL, SPACE);
            ui.label(words, Label::new(name).style(TITLE).centered())?;
            let id = Id::new("target").item(index as u64);
            ui.button(id, press, Button::new(name))?;
        }
        Ok(())
    })?;
    Ok(())
}

/// What the panel falls back to, over the same page.
fn solid(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    page(canvas, variant, Wall::Busy, DARK, PageId::Home)
}

/// Halfway from the notch to the panel, while the glass comes in.
fn opening(canvas: &Canvas<'_>, _: &Variant) -> Result<()> {
    let mut morph = Morph::new(reveal::Target::Small);
    morph.go(0.0, reveal::Target::Open, Pace::Full);
    let shape = morph.shape(OPENING_AT, canvas.size().width / 2.0);
    ground(canvas, Wall::Busy, &GLASS, &shape)
}

/// The open panel with one of its pages, over a wallpaper.
fn page(
    canvas: &Canvas<'_>,
    variant: &Variant,
    wall: Wall,
    palette: Palette,
    page: PageId,
) -> Result<()> {
    let geometry = ShellGeometry::open(MARGIN);
    ground(canvas, wall, &palette, &geometry)?;
    let mut world = World::new(variant.lang);
    world.palette = palette;
    let mut host = Host::with_pages(&shelf())?;
    host.open(Some(page));
    let body = Rect::new(geometry.left, 0.0, geometry.width, geometry.height);
    world.lend(variant.scale.factor(), |cx| {
        host.draw_open(canvas, cx, body)
    })?;
    Ok(())
}

/// The wallpaper with the shell on it. Behind glass the wallpaper is
/// blurred, as Windows does it.
fn ground(canvas: &Canvas<'_>, wall: Wall, palette: &Palette, shape: &ShellGeometry) -> Result<()> {
    let size = canvas.size();
    // Blurred with what lies around it, as on a real desktop.
    let around = 3 * BLUR_REACH as u32;
    let (width, height) = (size.width as u32 + around, size.height as u32 + around);
    let Some(sharp) = wall.picture(width, height) else {
        return Ok(());
    };
    cover(canvas, &sharp)?;
    let (true, Some(soft), Some(grain)) = (palette.glass, blurred(&sharp), shell::glass::grain())
    else {
        return shell::paint(canvas, shape, palette);
    };
    let edge = outline(shape);
    let inside = [Figure {
        start: edge.start,
        steps: &edge.steps,
    }];
    let below = Rect::new(0.0, FUSE, size.width, size.height - FUSE);
    let group = Group {
        bounds: below,
        opacity: 1.0,
        mask: Some(&inside),
    };
    canvas.group(&group, || cover(canvas, &soft))?;
    shell::paint_glass(canvas, shape, palette, &grain)
}

fn cover(canvas: &Canvas<'_>, picture: &Pixels) -> Result<()> {
    let painter = Painter::new(canvas)?;
    let bitmap = painter.upload(picture)?;
    let whole = Rect {
        origin: Point::new(0.0, 0.0),
        size: Size::new(picture.width() as f32, picture.height() as f32),
    };
    painter.picture(&bitmap, whole, whole, 0.0, 1.0);
    Ok(())
}
