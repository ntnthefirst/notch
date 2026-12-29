//! The logo as a scene: every size of the icon files as its own pixels,
//! on a dark and on a light surface, in colour and in one ink.

use windows::core::Result;

use super::art::Style;
use super::assets::APP_SIZES;
use super::raster::{draw_pixels, raster};
use crate::dev::offscreen::Offscreen;
use crate::dev::scenes::{Axes, Scene, Variant};
use crate::dev::svg::Frame;
use crate::geometry::{Point, Size, Step};
use crate::render::Canvas;
use crate::theme::Color;
use crate::theme::brand::{DARK_SURFACE, INK_ON_DARK, INK_ON_LIGHT, LIGHT_SURFACE};
use crate::theme::sheet::{ENLARGED, ENLARGED_ROW, GAP, HALF_WIDTH, LARGE, STRIP};

pub const SCENES: &[Scene] = &[Scene::new(
    "logo-sheet",
    Size::new(2.0 * HALF_WIDTH, HEIGHT),
    Axes::NONE,
    sheet,
)];

/// The large pictures, then per style a row of true sizes and a row of
/// enlarged pixels, with a gap around every row.
const HEIGHT: f32 = LARGE + 2.0 * (STRIP + ENLARGED_ROW) + 6.0 * GAP;

/// One half of the sheet: a surface and the ink that the mark has on it.
struct Half {
    left: f32,
    surface: Color,
    ink: Color,
}

const HALVES: [Half; 2] = [
    Half {
        left: 0.0,
        surface: DARK_SURFACE,
        ink: INK_ON_DARK,
    },
    Half {
        left: HALF_WIDTH,
        surface: LIGHT_SURFACE,
        ink: INK_ON_LIGHT,
    },
];

fn sheet(canvas: &Canvas<'_>, variant: &Variant) -> Result<()> {
    let offscreen = Offscreen::new()?;
    let scale = variant.scale.factor();
    for half in &HALVES {
        fill(canvas, half)?;
        let mut top = GAP;
        large(canvas, half, top, scale)?;
        top += LARGE + GAP;
        for style in Style::ALL {
            true_sizes(canvas, half, style, top, scale)?;
            top += STRIP + GAP;
            enlarged(canvas, &offscreen, half, style, top)?;
            top += ENLARGED_ROW + GAP;
        }
    }
    Ok(())
}

fn fill(canvas: &Canvas<'_>, half: &Half) -> Result<()> {
    let right = half.left + HALF_WIDTH;
    let corners = [
        Step::Line(Point::new(right, 0.0)),
        Step::Line(Point::new(right, HEIGHT)),
        Step::Line(Point::new(half.left, HEIGHT)),
    ];
    canvas.fill_path(Point::new(half.left, 0.0), &corners, half.surface)
}

/// Both styles at the largest icon size, side by side.
fn large(canvas: &Canvas<'_>, half: &Half, top: f32, scale: f32) -> Result<()> {
    let mut left = half.left + GAP;
    for style in Style::ALL {
        left += picture(
            canvas,
            half,
            style,
            Point::new(left, top),
            (LARGE as u32, scale),
        )? + GAP;
    }
    Ok(())
}

/// Every smaller icon size next to each other, a picture pixel on each
/// pixel of the image.
fn true_sizes(canvas: &Canvas<'_>, half: &Half, style: Style, top: f32, scale: f32) -> Result<()> {
    let mut left = half.left + GAP;
    for side in APP_SIZES.into_iter().filter(|side| (*side as f32) < LARGE) {
        left += picture(canvas, half, style, Point::new(left, top), (side, scale))? + GAP;
    }
    Ok(())
}

/// Draws the picture of `side` pixels so that it covers exactly that many
/// pixels of the image, whatever the scale. Returns its width in DIPs.
fn picture(
    canvas: &Canvas<'_>,
    half: &Half,
    style: Style,
    origin: Point,
    (side, scale): (u32, f32),
) -> Result<f32> {
    let drawing = style.drawing(side).map_err(std::io::Error::from)?;
    let width = side as f32 / scale;
    drawing.draw(canvas, Frame::square(origin, width), half.ink)?;
    Ok(width)
}

/// The smallest sizes again with every pixel as a square, to judge how the
/// drawing lands on the grid.
fn enlarged(
    canvas: &Canvas<'_>,
    offscreen: &Offscreen,
    half: &Half,
    style: Style,
    top: f32,
) -> Result<()> {
    let mut left = half.left + GAP;
    for (side, zoom) in ENLARGED {
        let drawing = style.drawing(side).map_err(std::io::Error::from)?;
        let pixels = raster(offscreen, &drawing, side, half.ink)?;
        draw_pixels(canvas, &pixels, Point::new(left, top), zoom)?;
        left += side as f32 * zoom + GAP;
    }
    Ok(())
}
