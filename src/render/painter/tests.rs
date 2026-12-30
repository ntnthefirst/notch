//! The painter and its layers, checked on the pixels they leave in an
//! image in memory.

use super::*;
use crate::dev::offscreen::{Offscreen, Pixel, Pixels};
use crate::geometry::Size;
use crate::render::Fade;
use crate::render::text::{Fit, Typesetter};
use crate::theme::typography::BODY;

const SIDE: u32 = 40;
const RED: Color = Color::rgb(255, 0, 0);
const SOLID_RED: Pixel = Pixel {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};

/// What a painter leaves on a transparent square of forty pixels.
fn drawn(paint: impl FnOnce(&Painter<'_>) -> Result<()>) -> Pixels {
    let offscreen = Offscreen::new().unwrap();
    let side = SIDE as f32;
    let target = offscreen.target(Size::new(side, side), 1.0).unwrap();
    target.draw(|canvas| paint(&Painter::new(canvas)?)).unwrap();
    target.pixels().unwrap()
}

fn alpha(pixels: &Pixels, x: u32, y: u32) -> u8 {
    pixels.get(x, y).unwrap().a
}

fn everything() -> Rect {
    Rect::new(0.0, 0.0, SIDE as f32, SIDE as f32)
}

#[test]
fn a_rectangle_on_whole_pixels_has_sharp_sides() {
    let pixels = drawn(|painter| {
        painter.fill_rect(Rect::new(10.0, 10.0, 20.0, 10.0), RED);
        Ok(())
    });
    assert_eq!(pixels.get(10, 10), Some(SOLID_RED));
    assert_eq!(pixels.get(29, 19), Some(SOLID_RED));
    for (x, y) in [(9, 10), (30, 19), (10, 9), (10, 20)] {
        assert_eq!(pixels.get(x, y), Some(Pixel::TRANSPARENT), "{x},{y}");
    }
}

#[test]
fn a_rounded_rectangle_leaves_its_corners_open() {
    let pixels = drawn(|painter| {
        painter.fill_rounded(Rect::new(4.0, 4.0, 32.0, 32.0), 16.0, RED);
        Ok(())
    });
    assert_eq!(alpha(&pixels, 20, 20), 255);
    assert!(alpha(&pixels, 20, 4) > 200);
    assert_eq!(alpha(&pixels, 5, 5), 0);
    assert_eq!(alpha(&pixels, 34, 34), 0);
}

#[test]
fn a_line_of_one_pixel_stays_one_pixel() {
    let pixels = drawn(|painter| {
        painter.stroke_rounded(Rect::new(10.5, 10.5, 19.0, 19.0), 0.0, 1.0, RED);
        Ok(())
    });
    assert_eq!(alpha(&pixels, 10, 20), 255);
    assert_eq!(alpha(&pixels, 9, 20), 0);
    assert_eq!(alpha(&pixels, 11, 20), 0);
    assert_eq!(alpha(&pixels, 20, 29), 255);
    assert_eq!(alpha(&pixels, 20, 30), 0);
}

#[test]
fn a_circle_is_filled_and_a_ring_is_open() {
    let center = Point::new(20.0, 20.0);
    let disc = drawn(|painter| {
        painter.fill_circle(center, 10.0, RED);
        Ok(())
    });
    assert_eq!(alpha(&disc, 20, 20), 255);
    assert!(alpha(&disc, 20, 11) > 200);
    assert_eq!(alpha(&disc, 20, 8), 0);
    assert_eq!(alpha(&disc, 11, 11), 0);
    let ring = drawn(|painter| {
        painter.stroke_circle(center, 10.0, 2.0, RED);
        Ok(())
    });
    assert_eq!(alpha(&ring, 20, 20), 0);
    assert!(alpha(&ring, 20, 10) > 200);
    assert_eq!(alpha(&ring, 20, 7), 0);
}

#[test]
fn an_arc_starts_at_the_top_and_runs_clockwise() {
    let pixels = drawn(|painter| painter.arc(Point::new(20.0, 20.0), 10.0, 0.0, 0.25, 2.0, RED));
    // Half past one is on it; the other three quarters are not.
    assert!(alpha(&pixels, 27, 12) > 200);
    for (x, y) in [(27, 27), (12, 27), (12, 12)] {
        assert_eq!(alpha(&pixels, x, y), 0, "{x},{y}");
    }
}

#[test]
fn an_arc_of_nothing_draws_nothing_and_a_full_one_closes() {
    let center = Point::new(20.0, 20.0);
    let none = drawn(|painter| painter.arc(center, 10.0, 0.3, 0.0, 2.0, RED));
    assert_eq!(alpha(&none, 20, 10), 0);
    let whole = drawn(|painter| painter.arc(center, 10.0, 0.3, 1.5, 2.0, RED));
    for (x, y) in [(20, 10), (29, 20), (20, 29), (10, 20)] {
        assert!(alpha(&whole, x, y) > 200, "{x},{y}");
    }
}

#[test]
fn text_is_smoothed_in_grey_without_coloured_fringes() {
    let text = Typesetter::new().unwrap();
    let layout = text.layout("Agenda", BODY, Fit::FREE).unwrap();
    let pixels = drawn(|painter| {
        painter.text(&layout, Point::new(2.0, 8.0), WHITE);
        Ok(())
    });
    let (mut inked, mut soft) = (0, 0);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let pixel = pixels.get(x, y).unwrap();
            assert!(pixel.r == pixel.g && pixel.g == pixel.b, "{x},{y}");
            inked += u32::from(pixel.a > 0);
            soft += u32::from(pixel.a > 0 && pixel.a < 255);
        }
    }
    assert!(inked > 0 && soft > 0);
}

#[test]
fn a_clip_cuts_off_what_is_drawn_outside_it() {
    let pixels = drawn(|painter| {
        painter.clip(Rect::new(10.0, 10.0, 10.0, 10.0), || {
            painter.fill_rect(everything(), RED);
            Ok(())
        })
    });
    assert_eq!(alpha(&pixels, 15, 15), 255);
    for (x, y) in [(9, 15), (20, 15), (15, 9), (15, 20)] {
        assert_eq!(alpha(&pixels, x, y), 0, "{x},{y}");
    }
}

#[test]
fn a_fade_runs_to_nothing_at_the_sides_named() {
    let down = drawn(|painter| {
        painter.fade(everything(), Fade::Vertical(10.0, 0.0), || {
            painter.fill_rect(everything(), RED);
            Ok(())
        })
    });
    assert!(alpha(&down, 20, 0) < 40);
    assert!((80..180).contains(&alpha(&down, 20, 5)));
    assert_eq!(alpha(&down, 20, 20), 255);
    assert_eq!(alpha(&down, 20, 39), 255);
    let across = drawn(|painter| {
        painter.fade(everything(), Fade::Horizontal(0.0, 10.0), || {
            painter.fill_rect(everything(), RED);
            Ok(())
        })
    });
    assert_eq!(alpha(&across, 0, 20), 255);
    assert!(alpha(&across, 39, 20) < 40);
}

#[test]
fn a_fade_of_no_length_only_cuts() {
    let pixels = drawn(|painter| {
        let window = Rect::new(0.0, 10.0, 40.0, 20.0);
        painter.fade(window, Fade::Vertical(0.0, 0.0), || {
            painter.fill_rect(everything(), RED);
            Ok(())
        })
    });
    assert_eq!(alpha(&pixels, 20, 10), 255);
    assert_eq!(alpha(&pixels, 20, 9), 0);
    assert_eq!(alpha(&pixels, 20, 30), 0);
}

#[test]
fn a_translucent_layer_fades_as_one_whole() {
    let pixels = drawn(|painter| {
        painter.translucent(everything(), 0.5, || {
            painter.fill_rect(Rect::new(0.0, 0.0, 30.0, 40.0), RED);
            painter.fill_rect(Rect::new(10.0, 0.0, 30.0, 40.0), RED);
            Ok(())
        })
    });
    let once = alpha(&pixels, 5, 20);
    assert!((126..=129).contains(&once), "{once}");
    // Where the two overlap it is no denser.
    assert_eq!(alpha(&pixels, 20, 20), once);
}

#[test]
fn scaling_shrinks_around_the_point_given() {
    let pixels = drawn(|painter| {
        painter.scaled(Point::new(20.0, 20.0), 0.5, || {
            painter.fill_rect(everything(), RED);
            Ok(())
        })?;
        // Afterwards the scale is gone again.
        painter.fill_rect(Rect::new(0.0, 0.0, 2.0, 2.0), RED);
        Ok(())
    });
    assert_eq!(alpha(&pixels, 20, 20), 255);
    assert_eq!(alpha(&pixels, 10, 10), 255);
    assert_eq!(alpha(&pixels, 9, 9), 0);
    assert_eq!(alpha(&pixels, 30, 30), 0);
    assert_eq!(alpha(&pixels, 1, 1), 255);
}

#[test]
fn a_glow_runs_out_to_nothing_on_all_sides() {
    let pixels = drawn(|painter| painter.glow(Point::new(20.0, 20.0), 16.0, RED));
    let from_middle: Vec<u8> = (20..40).map(|x| alpha(&pixels, x, 20)).collect();
    assert!(from_middle[0] > 230, "{from_middle:?}");
    assert!(from_middle.windows(2).all(|pair| pair[1] <= pair[0]));
    // Halfway a quarter of it is left.
    assert!((55..=75).contains(&from_middle[8]), "{from_middle:?}");
    for (x, y) in [(37, 20), (20, 37), (2, 20), (32, 32)] {
        assert!(alpha(&pixels, x, y) <= 1, "{x},{y}");
    }
}
