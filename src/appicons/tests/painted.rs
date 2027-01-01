//! Tiles as pixels: the plate and the icon on it.

use std::sync::Arc;

use super::super::{Tile, icon_area, icon_pixels, paint, turned};
use crate::dev::offscreen::{Offscreen, Pixel, Pixels};
use crate::geometry::{Point, Size};
use crate::platform::bitmap;
use crate::render::Painter;
use crate::theme::Color;
use crate::theme::appicons as tokens;

/// Free space around the tile in the image, in DIPs.
const MARGIN: f32 = 8.0;

fn painted(tile: &Tile, side: f32, scale: f32) -> Pixels {
    painted_for(false, tile, side, scale)
}

fn painted_for(light: bool, tile: &Tile, side: f32, scale: f32) -> Pixels {
    let offscreen = Offscreen::new().unwrap();
    let image = Size::new(side + 2.0 * MARGIN, side + 2.0 * MARGIN);
    let target = offscreen.target(image, scale).unwrap();
    target
        .draw(|canvas| {
            paint(
                &Painter::new(canvas)?,
                tile,
                Point::new(MARGIN, MARGIN),
                side,
                light,
            )
        })
        .unwrap();
    target.pixels().unwrap()
}

fn pixel_of(color: Color) -> Pixel {
    let channel = |value: f32| (value * 255.0).round() as u8;
    Pixel {
        r: channel(color.r),
        g: channel(color.g),
        b: channel(color.b),
        a: 255,
    }
}

/// The box around every pixel that is lighter than the plate, in pixels:
/// left, top, right and bottom, the last two just past the ink.
fn ink_box(pixels: &Pixels) -> (u32, u32, u32, u32) {
    let plate = pixel_of(tokens::PLATE);
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..pixels.height() {
        for x in 0..pixels.width() {
            let pixel = pixels.get(x, y).unwrap();
            // Well above the plate: the soft edge of the plate itself is
            // never lighter than the plate.
            if pixel.g > plate.g + 24 {
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + 1);
                bottom = bottom.max(y + 1);
            }
        }
    }
    (left, top, right, bottom)
}

#[test]
fn the_plate_is_a_square_with_round_corners() {
    for scale in [1.0, 1.5, 2.0] {
        let side = tokens::ROW_SIDE;
        let pixels = painted(&Tile::Generic, side, scale);
        let plate = pixel_of(tokens::PLATE);
        let at = |dips: f32| (dips * scale).round() as u32;
        let (near, far) = (at(MARGIN), at(MARGIN + side) - 1);
        let middle = at(MARGIN + side / 2.0);
        // The middle of every side is plate up to the last pixel.
        for (x, y) in [(middle, near), (middle, far), (near, middle), (far, middle)] {
            assert_eq!(pixels.get(x, y), Some(plate), "{x},{y} at {scale}");
        }
        // The corners of the square are cut off, and nothing is outside.
        for (x, y) in [(near, near), (far, near), (near, far), (far, far)] {
            assert_eq!(pixels.get(x, y), Some(Pixel::TRANSPARENT), "{x},{y}");
        }
        for (x, y) in [(middle, near - 1), (middle, far + 1), (near - 1, middle)] {
            assert_eq!(pixels.get(x, y), Some(Pixel::TRANSPARENT), "{x},{y}");
        }
    }
}

#[test]
fn the_icon_for_any_app_sits_where_the_icon_of_an_app_would() {
    for scale in [1.0_f32, 1.5, 2.0] {
        for side in [tokens::BADGE_SIDE, tokens::ROW_SIDE, tokens::LAUNCH_SIDE] {
            let (left, top, right, bottom) = ink_box(&painted(&Tile::Generic, side, scale));
            assert!(left < right && top < bottom, "{side} at {scale}: no ink");
            let area = icon_area(Point::new(MARGIN, MARGIN), side, scale);
            let near = |dips: f32| (dips * scale).floor() as u32;
            let far = |dips: f32| (dips * scale).ceil() as u32;
            assert!(left >= near(area.origin.x) && top >= near(area.origin.y));
            assert!(right <= far(area.origin.x + area.size.width));
            assert!(bottom <= far(area.origin.y + area.size.height));
            // Its drawing is as wide as high and has its middle in the
            // middle, so its ink is centred to within a pixel.
            let centre = (MARGIN + side / 2.0) * scale;
            assert!(((left + right) as f32 / 2.0 - centre).abs() <= 1.0);
            assert!(((top + bottom) as f32 / 2.0 - centre).abs() <= 1.0);
        }
    }
}

#[test]
fn the_icon_for_any_app_is_quieter_than_white() {
    let pixels = painted(&Tile::Generic, 64.0, 2.0);
    let all = (0..pixels.height()).flat_map(|y| (0..pixels.width()).map(move |x| (x, y)));
    let inks = all.filter_map(|(x, y)| pixels.get(x, y));
    let brightest = inks.map(|pixel| pixel.g).max().unwrap();
    assert!(brightest < 200 && brightest > pixel_of(tokens::PLATE).g + 60);
}

#[test]
fn an_icon_lands_pixel_for_pixel_in_the_middle_of_the_tile() {
    for scale in [1.0_f32, 1.5, 2.0] {
        for side in [tokens::BADGE_SIDE, tokens::ROW_SIDE, tokens::LAUNCH_SIDE] {
            let count = icon_pixels(side, scale);
            let white = [255, 255, 255, 255].repeat((count * count) as usize);
            let picture = bitmap::Pixels::new(count, count, white).unwrap();
            let pixels = painted(&Tile::Icon(Arc::new(picture)), side, scale);
            let (left, top, right, bottom) = ink_box(&pixels);
            // Exactly its own pixels: no soft edge around it.
            assert_eq!(
                (right - left, bottom - top),
                (count, count),
                "{side} at {scale}"
            );
            let white = Pixel {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            };
            assert_eq!(pixels.get(left, top), Some(white));
            assert_eq!(pixels.get(right - 1, bottom - 1), Some(white));
            assert_eq!(pixels.get(left - 1, top), Some(pixel_of(tokens::PLATE)));
            // These tiles are whole pixels at these scales, so the icon
            // is in the middle exactly.
            let centre = (MARGIN + side / 2.0) * scale;
            assert_eq!((left + right) as f32 / 2.0, centre, "{side} at {scale}");
            assert_eq!((top + bottom) as f32 / 2.0, centre, "{side} at {scale}");
        }
    }
}

#[test]
fn an_icon_of_another_size_is_fitted_to_the_same_area() {
    let side = tokens::ROW_SIDE;
    let count = icon_pixels(side, 1.0);
    // Twice the pixels that the tile shows, as after a change of scale.
    let large = bitmap::Pixels::new(
        2 * count,
        2 * count,
        vec![255; (16 * count * count) as usize],
    );
    let pixels = painted(&Tile::Icon(Arc::new(large.unwrap())), side, 1.0);
    let (left, top, right, bottom) = ink_box(&pixels);
    assert_eq!((right - left, bottom - top), (count, count));
}

#[test]
fn on_a_light_panel_the_plate_is_light_and_the_icon_dark() {
    let side = tokens::ROW_SIDE;
    let count = icon_pixels(side, 1.0);
    let white = vec![255; (4 * count * count) as usize];
    let picture = bitmap::Pixels::new(count, count, white).unwrap();
    let pixels = painted_for(true, &Tile::Icon(Arc::new(picture)), side, 1.0);
    let middle = (MARGIN + side / 2.0) as u32;
    let plate = pixels.get(middle, MARGIN as u32);
    assert_eq!(plate, Some(pixel_of(tokens::PLATE_LIGHT)));
    assert_eq!(pixels.get(middle, middle).unwrap().g, 0);
}

#[test]
fn a_turned_icon_is_just_as_see_through() {
    // White, half see-through white, dark grey and nothing at all.
    let bytes = vec![
        255, 255, 255, 255, 128, 128, 128, 128, 40, 40, 40, 255, 0, 0, 0, 0,
    ];
    let icon = bitmap::Pixels::new(4, 1, bytes).unwrap();
    let expected = [0, 0, 0, 255, 0, 0, 0, 128, 215, 215, 215, 255, 0, 0, 0, 0];
    assert_eq!(turned(&icon).unwrap().bytes(), expected);
}
