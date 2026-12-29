//! The imaging wrapper against real files, made in the test.

use std::path::{Path, PathBuf};

use windows::Win32::Graphics::Imaging::{
    GUID_ContainerFormatGif, GUID_ContainerFormatPng, GUID_WICPixelFormat48bppRGB,
};

use super::testing::{Sample, Seen, profile_path, read, write};
use super::*;
use crate::platform::com::{Apartment, Threading};
use crate::platform::scratch::Scratch;
use crate::theme::convert::JPEG_QUALITY;

const LOSSLESS: [Container; 3] = [Container::Png, Container::Bmp, Container::Tiff];

fn extension(container: Container) -> &'static str {
    match container {
        Container::Jpeg => "jpg",
        Container::Png => "png",
        Container::Bmp => "bmp",
        Container::Tiff => "tiff",
        Container::Gif => "gif",
    }
}

/// Pixels from a function of the position.
pub(super) fn paint((width, height): (u32, u32), colour: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let positions = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    positions.flat_map(|(x, y)| colour(x, y)).collect()
}

/// A different, solid colour for every pixel of a small picture.
pub(super) fn patchwork(x: u32, y: u32) -> [u8; 4] {
    let wrap = |value: u32| (value % 256) as u8;
    [
        wrap(40 + x * 60),
        wrap(30 + y * 90),
        wrap(200 + x * 206),
        255,
    ]
}

pub(super) fn save_as(source: &Path, container: Container, change: impl Fn(&mut Picture)) -> Seen {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let imaging = Imaging::new().unwrap();
    let mut picture = imaging.open(source).unwrap();
    change(&mut picture);
    let target = source.with_extension(format!("out.{}", extension(container)));
    let quality = JPEG_QUALITY;
    let encoding = Encoding { container, quality };
    picture.save(&target, encoding, &mut |_| true).unwrap();
    let seen = read(&target);
    assert_eq!(seen.size, picture.size());
    seen
}

pub(super) fn close(a: [u8; 4], b: [u8; 4], by: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= by)
}

#[test]
fn lossless_formats_keep_every_pixel() {
    let scratch = Scratch::new("wic-lossless");
    let folder = scratch.path().to_owned();
    let pixels = paint((4, 3), patchwork);
    let source = folder.join("source.png");
    write(&source, &Sample::new(Container::Png, (4, 3), &pixels));
    for container in LOSSLESS {
        let seen = save_as(&source, container, |_| {});
        assert_eq!(seen.size, (4, 3));
        assert!(seen.bgra == pixels, "{container:?}");
    }
}

#[test]
fn jpeg_and_gif_keep_the_picture_within_what_they_can_hold() {
    let scratch = Scratch::new("wic-lossy");
    let folder = scratch.path().to_owned();
    // Large flat fields, which JPEG keeps almost exactly.
    let size = (64, 48);
    let field = |x: u32, y: u32| patchwork(x / 16, y / 16);
    let source = folder.join("source.png");
    write(
        &source,
        &Sample::new(Container::Png, size, &paint(size, field)),
    );
    for container in [Container::Jpeg, Container::Gif] {
        let seen = save_as(&source, container, |_| {});
        for (x, y) in [(8, 8), (24, 8), (40, 24), (56, 40)] {
            let (got, wanted) = (seen.pixel(x, y), field(x, y));
            assert!(close(got, wanted, 6), "{container:?} {got:?} {wanted:?}");
        }
    }
}

#[test]
fn transparency_is_kept_or_turns_white() {
    let scratch = Scratch::new("wic-alpha");
    let folder = scratch.path().to_owned();
    let size = (32, 32);
    // Left half solid red, right half fully see-through green.
    let halves = |x: u32, _| {
        if x < 16 {
            [0, 0, 255, 255]
        } else {
            [0, 255, 0, 0]
        }
    };
    let source = folder.join("source.png");
    write(
        &source,
        &Sample::new(Container::Png, size, &paint(size, halves)),
    );

    for container in [Container::Png, Container::Tiff] {
        let seen = save_as(&source, container, |_| {});
        assert_eq!(seen.pixel(4, 4), [0, 0, 255, 255], "{container:?}");
        assert_eq!(seen.pixel(28, 4)[3], 0, "{container:?}");
    }
    for container in [Container::Jpeg, Container::Bmp] {
        let seen = save_as(&source, container, |_| {});
        assert!(
            close(seen.pixel(4, 4), [0, 0, 255, 255], 6),
            "{container:?}"
        );
        assert!(close(seen.pixel(28, 4), [255; 4], 6), "{container:?}");
    }
    let gif = save_as(&source, Container::Gif, |_| {});
    assert_eq!(gif.container, GUID_ContainerFormatGif);
    assert!(close(gif.pixel(4, 4), [0, 0, 255, 255], 6));
    assert_eq!(gif.pixel(28, 4)[3], 0);
    // And a GIF with a see-through colour reads back the same way.
    let gif_file = source.with_extension("out.gif");
    let again = save_as(&gif_file, Container::Png, |_| {});
    assert_eq!(again.pixel(28, 4)[3], 0);
    assert!(close(again.pixel(4, 4), [0, 0, 255, 255], 6));
}

#[test]
fn the_colour_profile_travels_along_where_the_format_has_room() {
    let scratch = Scratch::new("wic-profile");
    let folder = scratch.path().to_owned();
    let pixels = paint((8, 8), patchwork);
    let source = folder.join("source.tiff");
    let mut sample = Sample::new(Container::Tiff, (8, 8), &pixels);
    sample.profile = true;
    write(&source, &sample);
    let profile = std::fs::read(profile_path()).unwrap();
    assert!(read(&source).profile.as_ref() == Some(&profile));

    for container in [Container::Jpeg, Container::Png, Container::Tiff] {
        let seen = save_as(&source, container, |_| {});
        assert!(seen.profile.as_ref() == Some(&profile), "{container:?}");
    }
    // The others are written without, and not refused.
    for container in [Container::Bmp, Container::Gif] {
        assert_eq!(save_as(&source, container, |_| {}).size, (8, 8));
    }
}

#[test]
fn grey_stays_grey_and_deep_colour_is_brought_to_eight_bits() {
    let scratch = Scratch::new("wic-depth");
    let folder = scratch.path().to_owned();
    let size = (16, 16);
    let ramp = |x: u32, _| [(x * 16) as u8, (x * 16) as u8, (x * 16) as u8, 255];
    let pixels = paint(size, ramp);

    let grey = folder.join("grey.png");
    let mut sample = Sample::new(Container::Png, size, &pixels);
    sample.format = Some(GUID_WICPixelFormat8bppGray);
    write(&grey, &sample);
    for container in [Container::Png, Container::Jpeg, Container::Tiff] {
        let seen = save_as(&grey, container, |_| {});
        assert_eq!(seen.format, GUID_WICPixelFormat8bppGray, "{container:?}");
    }
    assert!(save_as(&grey, Container::Bmp, |_| {}).bgra == pixels);

    let deep = folder.join("deep.png");
    let mut sample = Sample::new(Container::Png, size, &pixels);
    sample.format = Some(GUID_WICPixelFormat48bppRGB);
    write(&deep, &sample);
    let seen = save_as(&deep, Container::Png, |_| {});
    assert_eq!(seen.format, GUID_WICPixelFormat24bppBGR);
    assert!(seen.bgra == pixels);
}

#[test]
fn the_resolution_travels_along() {
    let scratch = Scratch::new("wic-dpi");
    let folder = scratch.path().to_owned();
    let pixels = paint((4, 4), patchwork);
    let source = folder.join("source.tiff");
    let mut sample = Sample::new(Container::Tiff, (4, 4), &pixels);
    sample.dpi = Some(300.0);
    write(&source, &sample);
    for container in [Container::Jpeg, Container::Png, Container::Tiff] {
        let seen = save_as(&source, container, |_| {});
        assert!(
            (seen.dpi.0 - 300.0).abs() < 0.5,
            "{container:?} {:?}",
            seen.dpi
        );
        assert!(
            (seen.dpi.1 - 300.0).abs() < 0.5,
            "{container:?} {:?}",
            seen.dpi
        );
    }
}

/// A picture with enough detail for the JPEG quality to matter.
fn noisy(folder: &Path, size: (u32, u32)) -> PathBuf {
    let noise = |x: u32, y: u32| {
        let value = x
            .wrapping_mul(2_654_435_761)
            .wrapping_add(y.wrapping_mul(40_503))
            >> 13;
        [value as u8, (value >> 3) as u8, (value >> 6) as u8, 255]
    };
    let source = folder.join("noisy.png");
    write(
        &source,
        &Sample::new(Container::Png, size, &paint(size, noise)),
    );
    source
}

#[test]
fn a_lower_jpeg_quality_makes_a_smaller_file() {
    let scratch = Scratch::new("wic-quality");
    let folder = scratch.path().to_owned();
    let source = noisy(&folder, (96, 96));
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let picture = Imaging::new().unwrap().open(&source).unwrap();
    let low = picture.jpeg(30, &mut |_| true).unwrap();
    let high = picture.jpeg(95, &mut |_| true).unwrap();
    assert!(low.len() * 2 < high.len(), "{} {}", low.len(), high.len());
    for bytes in [&low, &high] {
        assert!(bytes.starts_with(&[0xFF, 0xD8]));
        assert!(bytes.ends_with(&[0xFF, 0xD9]));
    }
    // The bytes in memory are a whole JPEG file.
    let file = folder.join("from-memory.jpg");
    std::fs::write(&file, &high).unwrap();
    assert_eq!(read(&file).size, (96, 96));
}

#[test]
fn progress_runs_to_the_end_and_can_stop_the_work() {
    let scratch = Scratch::new("wic-progress");
    let folder = scratch.path().to_owned();
    // Larger than one strip, so there is a halfway.
    let source = noisy(&folder, (700, 700));
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let picture = Imaging::new().unwrap().open(&source).unwrap();
    let container = Container::Png;
    let quality = JPEG_QUALITY;

    let mut steps = Vec::new();
    let target = folder.join("whole.png");
    let mut record = |done: f32| {
        steps.push(done);
        true
    };
    picture
        .save(&target, Encoding { container, quality }, &mut record)
        .unwrap();
    assert!(steps.len() > 1);
    assert!(steps.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(steps.last(), Some(&1.0));
    assert_eq!(read(&target).container, GUID_ContainerFormatPng);

    let stopped = folder.join("stopped.png");
    let result = picture.save(&stopped, Encoding { container, quality }, &mut |_| false);
    assert!(matches!(result, Err(Failure::Stopped)));
}

#[test]
fn only_an_upright_plain_jpeg_can_be_used_as_it_is() {
    let scratch = Scratch::new("wic-plain-jpeg");
    let folder = scratch.path().to_owned();
    let pixels = paint((16, 16), patchwork);
    let plain = folder.join("plain.jpg");
    write(&plain, &Sample::new(Container::Jpeg, (16, 16), &pixels));
    let turned = folder.join("turned.jpg");
    let mut sample = Sample::new(Container::Jpeg, (16, 16), &pixels);
    sample.tag = Some(8);
    write(&turned, &sample);
    let png = folder.join("other.png");
    write(&png, &Sample::new(Container::Png, (16, 16), &pixels));

    let _com = Apartment::enter(Threading::Multi).unwrap();
    let imaging = Imaging::new().unwrap();
    assert!(imaging.open(&plain).unwrap().is_plain_jpeg());
    assert!(!imaging.open(&turned).unwrap().is_plain_jpeg());
    assert!(!imaging.open(&png).unwrap().is_plain_jpeg());
}

#[test]
fn a_file_that_is_no_picture_does_not_open() {
    let scratch = Scratch::new("wic-no-picture");
    let folder = scratch.path().to_owned();
    let text = folder.join("notes.png");
    std::fs::write(&text, "these are words, not pixels").unwrap();
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let imaging = Imaging::new().unwrap();
    assert!(imaging.open(&text).is_err());
    assert!(imaging.open(&folder.join("missing.png")).is_err());
}
