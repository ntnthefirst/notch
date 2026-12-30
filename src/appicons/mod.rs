//! App tiles: the small square that shows which app something comes from.
//!
//! A media source, a notification, a call, something on the clipboard and
//! an app to open all show the same tile. On it is one of three things:
//! - the mark of the app's maker, for the few makers whose terms allow
//!   that (`brand`);
//! - the app's own icon as Windows has it, in gray (`system`);
//! - the icon of the family that stands for any app, while the icon loads
//!   and when there is none.
//!
//! [`AppIcons::resolve`] says which, [`paint`] draws it.

pub mod brand;
pub mod cache;
pub mod glyph;
pub mod gray;
pub mod plate;
#[cfg(feature = "dev")]
pub mod scenes;
pub mod system;

use std::sync::Arc;

use glyph::Glyph;
use system::{Answer, Fetch, Icons, MakeFetch, Source, Wanted};

use crate::geometry::{Point, Rect, Size, Step};
use crate::icons::{self, Icon, Style};
use crate::platform::app_icon::ShellIcons;
use crate::platform::bitmap::Pixels;
use crate::render::{Canvas, Figure, Paint, Painter, Result};
use crate::theme::appicons as tokens;

/// What is known about an app. Whoever shows a tile passes on the name it
/// got from Windows, as it got it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AppIdentity {
    /// The program: the full path of its executable, or only its file
    /// name. Its own icon is found with a full path only.
    Program(String),
    /// The full path of a shortcut to the app.
    Shortcut(String),
    /// The app user model id, as notifications, media sessions and the
    /// Start menu carry it.
    AppId(String),
    /// The family name of the app's package.
    Family(String),
}

/// What a tile shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Tile {
    /// The mark of the app's maker.
    Brand(&'static Glyph),
    /// The app's own icon, in gray, as the panel draws every picture.
    Icon(Arc<Pixels>),
    /// The icon that stands for any app.
    Generic,
}

/// Says what the tile of an app shows, and keeps the icons that takes.
pub struct AppIcons {
    icons: Icons,
}

impl AppIcons {
    /// With the icons Windows has. `on_ready` is called, on another
    /// thread, each time an icon that was asked for has been looked up:
    /// the tiles should then be resolved and drawn again.
    pub fn new(on_ready: impl Fn() + Send + Sync + 'static) -> Self {
        let from_shell = || Box::new(ShellIcons::new()) as Box<dyn Fetch>;
        Self::with_fetch(Arc::new(from_shell), on_ready)
    }

    /// With icons from somewhere else, for tests.
    pub fn with_fetch(
        make_fetch: Arc<MakeFetch>,
        on_ready: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            icons: Icons::new(make_fetch, on_ready),
        }
    }

    /// What the tile of `app` shows now, on a tile with this side in DIPs
    /// on a display with this scale. Never waits: an icon that is not
    /// there yet is asked for, and the tile is generic until it arrives.
    pub fn resolve(&mut self, app: &AppIdentity, side: f32, scale: f32) -> Tile {
        if let Some(mark) = brand::find(app) {
            return Tile::Brand(mark);
        }
        let Some(source) = Source::of(app) else {
            return Tile::Generic;
        };
        let wanted = Wanted {
            source,
            side: icon_pixels(side, scale),
        };
        match self.icons.get(&wanted) {
            Answer::Ready(picture) => Tile::Icon(picture),
            Answer::Loading | Answer::Nothing => Tile::Generic,
        }
    }

    /// Lets go of every icon and of the thread that loads them. For when
    /// the panel hides. Tiles that were resolved before stay valid.
    pub fn release(&mut self) {
        self.icons.release();
    }

    /// How many icons are kept, and how many bytes of pixels they hold.
    pub fn kept(&self) -> (usize, usize) {
        self.icons.kept()
    }
}

/// How far a length may be from a whole number of pixels and still count
/// as one. Sides and scales are fractions that do not always multiply to
/// a whole number exactly.
const WHOLE_PIXEL_SLACK: f32 = 1e-3;

/// The width and height, in pixels, of the icon on a tile.
pub fn icon_pixels(side: f32, scale: f32) -> u32 {
    let tile = side * scale;
    let exact = tile * tokens::ICON_SHARE;
    let mut pixels = exact.round();
    // A tile of a whole number of pixels gets an icon that leaves as many
    // pixels free on one side as on the other.
    let whole = (tile - tile.round()).abs() < WHOLE_PIXEL_SLACK;
    if whole && (tile.round() - pixels) % 2.0 != 0.0 {
        pixels += if exact > pixels { 1.0 } else { -1.0 };
    }
    // Not a number becomes the smallest icon.
    (pixels.max(1.0) as u32).min(tokens::ICON_SIDE_MAX)
}

/// Where the icon goes on a tile whose top left corner is at `corner`:
/// centred, and moved to whole pixels so that it stays as sharp as
/// Windows made it.
pub fn icon_area(corner: Point, side: f32, scale: f32) -> Rect {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let extent = icon_pixels(side, scale) as f32 / scale;
    let snap = |at: f32| (at * scale).round() / scale;
    Rect {
        origin: Point::new(
            snap(corner.x + (side - extent) / 2.0),
            snap(corner.y + (side - extent) / 2.0),
        ),
        size: Size::new(extent, extent),
    }
}

/// A picture with square corners, drawn at full strength.
const SQUARE: f32 = 0.0;
const OPAQUE: f32 = 1.0;

/// Draws a tile with this side, in DIPs, with its top left corner at
/// `corner`.
///
/// The pixels of an icon are handed to the render target each time one
/// is drawn here. A page that draws a tile frame after frame can give
/// the pixels of [`Tile::Icon`] to the image element of the kit, in
/// [`icon_area`]: the kit keeps them at the render target.
pub fn paint(painter: &Painter<'_>, tile: &Tile, corner: Point, side: f32) -> Result<()> {
    let canvas = painter.canvas();
    paint_plate(canvas, corner, side)?;
    match tile {
        Tile::Brand(mark) => paint_mark(canvas, mark, corner, side),
        Tile::Icon(pixels) => {
            let area = icon_area(corner, side, canvas.scale());
            let whole = Rect::new(0.0, 0.0, pixels.width() as f32, pixels.height() as f32);
            let picture = painter.upload(pixels)?;
            painter.picture(&picture, whole, area, SQUARE, OPAQUE);
            Ok(())
        }
        // In the place of the icon it stands in for, so that nothing
        // moves when that icon arrives.
        Tile::Generic => icons::paint(
            canvas,
            Icon::Apps,
            icon_area(corner, side, canvas.scale()),
            tokens::QUIET_INK,
            Style::Outline,
        ),
    }
}

/// The plate under every tile. The one place to change when the plate
/// becomes glass.
fn paint_plate(canvas: &Canvas<'_>, corner: Point, side: f32) -> Result<()> {
    let outline = plate::outline(corner, side);
    canvas.fill_path(outline.start, &outline.steps, tokens::PLATE)
}

fn paint_mark(canvas: &Canvas<'_>, mark: &Glyph, corner: Point, side: f32) -> Result<()> {
    let fit = mark.fit(corner, side, mark.extent_on(side));
    let steps: Vec<Vec<Step>> = mark
        .figures
        .iter()
        .map(|figure| figure.steps.iter().map(|step| fit.step(step)).collect())
        .collect();
    let figures: Vec<Figure<'_>> = mark
        .figures
        .iter()
        .zip(&steps)
        .map(|(figure, steps)| Figure {
            start: fit.point(figure.start),
            steps,
        })
        .collect();
    canvas.fill_shape(&figures, mark.rule, Paint::Solid(tokens::INK))
}

#[cfg(test)]
mod tests;
