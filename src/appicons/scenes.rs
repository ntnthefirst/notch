//! App tiles as a scene for the dev renderer: a few painted icons, on
//! tiles of every size.
//!
//! The icons are painted here and go the way every icon goes, so the
//! gray, the size and the place on the tile are the real ones. The icons
//! of the PC are left alone: a scene looks the same everywhere, and shows
//! nothing of what the user has installed.

use windows::core::Result;

use super::cache::Found;
use super::gray::Picture;
use super::system::prepare;
use super::{Tile, icon_pixels, paint};
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::geometry::{Point, Size, Step};
use crate::render::{Canvas, Painter};
use crate::theme::Palette;
use crate::theme::appicons::{BADGE_SIDE, LAUNCH_SIDE, ROW_SIDE};
use crate::theme::palette::{DARK, LIGHT};
use crate::theme::sheet::{APP_TILE_LARGE, GAP};

pub const SCENES: &[Scene] = &[
    Scene::new(
        "appicons-sheet",
        Size::new(WIDTH, HEIGHT),
        Axes::NONE,
        |canvas, variant| sheet(canvas, variant, &DARK),
    ),
    Scene::new(
        "light-appicons-sheet",
        Size::new(WIDTH, HEIGHT),
        Axes::NONE,
        |canvas, variant| sheet(canvas, variant, &LIGHT),
    ),
];

/// One row per size of tile, the largest last. That one is no size of the
/// panel: it is there to compare the weight and the centring of what is
/// on the tiles.
const SIDES: [f32; 4] = [BADGE_SIDE, ROW_SIDE, LAUNCH_SIDE, APP_TILE_LARGE];

/// The apps on a row with an icon of their own: every shape in every
/// colour.
const APPS: usize = SHAPES.len() * COLOURS.len();
/// The tiles of a row: the icon for any app, then the apps.
/// Every row starts at the left; the widest one sets the width of the
/// sheet.
const COLUMNS: usize = 1 + APPS;
const WIDTH: f32 = GAP + COLUMNS as f32 * (APP_TILE_LARGE + GAP);
const HEIGHT: f32 = BADGE_SIDE + ROW_SIDE + LAUNCH_SIDE + APP_TILE_LARGE + 5.0 * GAP;

/// The outline of a painted icon.
#[derive(Clone, Copy)]
enum Shape {
    Disc,
    Ring,
    Square,
}

const SHAPES: [Shape; 3] = [Shape::Disc, Shape::Ring, Shape::Square];
/// The colours of a painted icon, as blue, green and red: at its top and
/// at its bottom.
type Shade = [[u8; 3]; 2];
/// One bright, one nearly black and one nearly white, which the gray has
/// to keep apart from the tile.
const COLOURS: [Shade; 3] = [
    [[196, 214, 88], [84, 92, 29]],
    [[92, 84, 80], [30, 22, 20]],
    [[250, 250, 250], [196, 204, 212]],
];
/// The hole of a ring and the empty border of a square, as parts of half
/// the side.
const HOLE: f32 = 0.5;
const SQUARE: f32 = 0.86;

impl Shape {
    /// How much of the pixel at this distance from the centre is covered,
    /// with a soft edge of one pixel.
    fn covers(self, x: f32, y: f32, half: f32) -> f32 {
        let inside = |edge: f32, at: f32| (edge - at + 0.5).clamp(0.0, 1.0);
        match self {
            Self::Disc => inside(half, x.hypot(y)),
            Self::Ring => inside(half, x.hypot(y)) * (1.0 - inside(half * HOLE, x.hypot(y))),
            Self::Square => inside(half * SQUARE, x.abs().max(y.abs())),
        }
    }

    fn paint(self, [top, bottom]: Shade, side: u32) -> Option<Picture> {
        let half = side as f32 / 2.0;
        let from_centre = |at: u32| at as f32 + 0.5 - half;
        let mut pixels = Vec::new();
        for y in 0..side {
            let down = y as f32 / side as f32;
            for x in 0..side {
                let covered = self.covers(from_centre(x), from_centre(y), half);
                let colour = top.iter().zip(bottom).map(|(top, bottom)| {
                    let channel = f32::from(*top) * (1.0 - down) + f32::from(bottom) * down;
                    (channel * covered) as u8
                });
                pixels.extend(colour);
                pixels.push((f32::from(u8::MAX) * covered) as u8);
            }
        }
        Picture::new(side, side, pixels)
    }
}

/// The tile of an app, once its icon is there.
fn tile(shape: Shape, shade: Shade, pixels: u32) -> Tile {
    match prepare(shape.paint(shade, pixels)) {
        Found::Icon(picture) => Tile::Icon(picture),
        Found::Nothing => Tile::Generic,
    }
}

/// Every tile of a row.
fn tiles(side: f32, scale: f32) -> Vec<Tile> {
    let mut row = vec![Tile::Generic];
    let pixels = icon_pixels(side, scale);
    for shape in SHAPES {
        row.extend(COLOURS.map(|shade| tile(shape, shade, pixels)));
    }
    row
}

fn sheet(canvas: &Canvas<'_>, variant: &Variant, set: &Palette) -> Result<()> {
    let corners = [
        Step::Line(Point::new(WIDTH, 0.0)),
        Step::Line(Point::new(WIDTH, HEIGHT)),
        Step::Line(Point::new(0.0, HEIGHT)),
    ];
    canvas.fill_path(Point::new(0.0, 0.0), &corners, set.shell)?;
    let scale = variant.scale.factor();
    let painter = Painter::new(canvas)?;
    let mut top = GAP;
    for side in SIDES {
        let mut left = GAP;
        for tile in &tiles(side, scale) {
            paint(&painter, tile, Point::new(left, top), side, set.is_light())?;
            left += side + GAP;
        }
        top += side + GAP;
    }
    Ok(())
}
