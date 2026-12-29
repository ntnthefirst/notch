//! Every scene renders off screen, and the shell has the pixels it should.

// Clippy allows unwrap in test functions but cannot tell that the helpers
// in this file belong to them. A helper that fails should fail the test.
#![allow(clippy::unwrap_used)]

use notch::dev::offscreen::{Offscreen, Pixel, Pixels};
use notch::dev::scenes::{self, Backdrop, Scale, Scene, Variant};
use notch::shell::ShellGeometry;
use notch::strings::Lang;
use notch::theme::scene::MARGIN;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// Largest difference, per channel, between a pixel and its mirror image.
/// Direct2D turns a curve into line pieces in the direction it is drawn,
/// and the right side of the shell is drawn upwards where the left side is
/// drawn downwards. A few edge pixels differ by a few percent of coverage,
/// far below what an eye can see. A shape that is really lopsided is off
/// by a whole pixel, which is the full range.
const MIRROR_TOLERANCE: u8 = 16;

/// The shell scenes with the geometry they draw.
const SHELLS: [(&str, ShellGeometry); 2] = [
    ("shell-small", ShellGeometry::small(MARGIN)),
    ("shell-open", ShellGeometry::open(MARGIN)),
];

/// Where the body of a shell lies in an image, in pixels.
struct Body {
    left: u32,
    /// The first column right of the body.
    right: u32,
    /// The first row below the body.
    bottom: u32,
    /// A row through the straight part of the sides, between the shoulders
    /// and the lower corners.
    straight_row: u32,
}

/// The width and height that the header of a PNG file states.
fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[12..16], b"IHDR");
    let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (number(16), number(20))
}

fn pixels_for(dips: f32, scale: Scale) -> u32 {
    (dips * scale.factor()).ceil() as u32
}

fn variant(scale: Scale) -> Variant {
    Variant {
        scale,
        lang: Lang::Nl,
        surface: scenes::Surface::Glass,
    }
}

fn scene_named(name: &str) -> &'static Scene {
    scenes::all().find(|scene| scene.name == name).unwrap()
}

/// The pixels of a scene as a window would hold them: nothing behind it.
fn bare_pixels(offscreen: &Offscreen, scene: &Scene, scale: Scale) -> Pixels {
    scene
        .render(offscreen, &variant(scale), Backdrop::Transparent)
        .unwrap()
        .pixels()
        .unwrap()
}

/// Runs `check` on the bare pixels of both shell scenes at every scale.
fn for_each_shell(check: impl Fn(&str, &Pixels, &Body)) {
    let offscreen = Offscreen::new().unwrap();
    for (name, geometry) in SHELLS {
        let scene = scene_named(name);
        let straight_from = geometry.shoulder_reach();
        let straight_to = geometry.height - geometry.corner_reach();
        assert!(straight_from < straight_to, "{name} has no straight sides");
        for scale in Scale::ALL {
            let pixels = bare_pixels(&offscreen, scene, scale);
            let body = Body {
                left: pixels_for(geometry.left, scale),
                right: pixels_for(geometry.left + geometry.width, scale),
                bottom: pixels_for(geometry.height, scale),
                straight_row: ((straight_from + straight_to) / 2.0 * scale.factor()) as u32,
            };
            let label = format!("{name} at {}%", scale.percent());
            check(&label, &pixels, &body);
        }
    }
}

#[test]
fn every_scene_renders_at_every_scale_as_a_png_of_the_right_size() {
    let offscreen = Offscreen::new().unwrap();
    let mut rendered = 0;
    for scene in scenes::all() {
        let variants = scene.variants();
        for scale in Scale::ALL {
            assert!(
                variants.iter().any(|variant| variant.scale == scale),
                "{} has no variant at {}%",
                scene.name,
                scale.percent()
            );
        }
        for variant in &variants {
            let label = scene.file_name(variant);
            let expected = (
                pixels_for(scene.size.width, variant.scale),
                pixels_for(scene.size.height, variant.scale),
            );
            let image = scene.render(&offscreen, variant, Backdrop::Desk).unwrap();
            assert_eq!((image.width(), image.height()), expected, "{label}");
            let png = image.png().unwrap();
            assert_eq!(&png[..8], &PNG_SIGNATURE[..], "{label}");
            assert_eq!(png_size(&png), expected, "{label}");
            rendered += 1;
        }
    }
    assert!(rendered >= 6);
}

#[test]
fn every_variant_of_every_scene_gets_its_own_file() {
    let mut names = std::collections::HashSet::new();
    for scene in scenes::all() {
        for variant in scene.variants() {
            let name = scene.file_name(&variant);
            assert!(names.insert(name.clone()), "{name} is used twice");
        }
    }
}

#[test]
fn the_backdrop_fills_what_the_scene_leaves_open() {
    let offscreen = Offscreen::new().unwrap();
    let image = scene_named("shell-small")
        .render(&offscreen, &variant(Scale::Percent100), Backdrop::Desk)
        .unwrap();
    let corner = image.pixels().unwrap().get(0, 0).unwrap();
    assert_eq!(corner.a, 255);
    assert_ne!(corner, Pixel::BLACK);
}

#[test]
fn the_shell_is_opaque_black_along_the_top_edge() {
    for_each_shell(|label, pixels, body| {
        let centre = pixels.width() / 2;
        assert_eq!(pixels.get(centre, 0), Some(Pixel::BLACK), "{label}");
        // Fused to the screen edge: no soft or open pixel anywhere on the
        // top row of the body.
        for x in body.left..body.right {
            assert_eq!(pixels.get(x, 0), Some(Pixel::BLACK), "{label}, x {x}");
        }
    });
}

#[test]
fn the_shell_is_opaque_black_from_top_to_bottom() {
    for_each_shell(|label, pixels, body| {
        let centre = pixels.width() / 2;
        for y in 0..body.bottom {
            assert_eq!(pixels.get(centre, y), Some(Pixel::BLACK), "{label}, y {y}");
        }
    });
}

#[test]
fn everything_outside_the_shell_is_fully_transparent() {
    for_each_shell(|label, pixels, body| {
        let last_x = pixels.width() - 1;
        let last_y = pixels.height() - 1;
        let outside = [
            // The corners of the image.
            (0, 0),
            (last_x, 0),
            (0, last_y),
            (last_x, last_y),
            // The square corners of the body, which the round ones cut off.
            (body.left, body.bottom - 1),
            (body.right - 1, body.bottom - 1),
            // Straight below the body.
            (pixels.width() / 2, body.bottom),
            // Beside the body, below the shoulders.
            (body.left - 1, body.straight_row),
            (body.right, body.straight_row),
        ];
        for (x, y) in outside {
            assert_eq!(
                pixels.get(x, y),
                Some(Pixel::TRANSPARENT),
                "{label}, at {x},{y}"
            );
        }
    });
}

#[test]
fn the_shell_is_the_same_left_and_right() {
    for_each_shell(|label, pixels, _| {
        let width = pixels.width();
        for y in 0..pixels.height() {
            for x in 0..width / 2 {
                let here = pixels.get(x, y).unwrap();
                let there = pixels.get(width - 1 - x, y).unwrap();
                let apart = here.a.abs_diff(there.a);
                assert!(
                    apart <= MIRROR_TOLERANCE,
                    "{label}: {here:?} at {x},{y} against {there:?} in the mirror"
                );
            }
        }
    });
}

#[test]
fn the_straight_sides_of_the_shell_are_not_blurred() {
    for_each_shell(|label, pixels, body| {
        // Straight edges land on whole pixels at every scale, so a row
        // through the straight part of the sides goes from nothing to
        // black with no half-covered pixel between.
        let row = body.straight_row;
        for x in 0..pixels.width() {
            let expected = if (body.left..body.right).contains(&x) {
                Pixel::BLACK
            } else {
                Pixel::TRANSPARENT
            };
            assert_eq!(pixels.get(x, row), Some(expected), "{label}, at {x},{row}");
        }
    });
}

#[test]
fn the_bottom_edge_of_the_shell_is_not_blurred() {
    for_each_shell(|label, pixels, body| {
        let centre = pixels.width() / 2;
        assert_eq!(
            pixels.get(centre, body.bottom - 1),
            Some(Pixel::BLACK),
            "{label}"
        );
        assert_eq!(
            pixels.get(centre, body.bottom),
            Some(Pixel::TRANSPARENT),
            "{label}"
        );
    });
}
