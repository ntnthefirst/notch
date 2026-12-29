//! Turning and shrinking pictures, against real files.

use super::testing::{Sample, read, write};
use super::tests::{close, paint, patchwork, save_as};
use super::*;
use crate::platform::scratch::Scratch;

/// Where a stored pixel ends up when a picture is stood upright, worked
/// out from what the orientation tag means.
fn upright_position(turn: Turn, (width, height): (u32, u32), (x, y): (u32, u32)) -> (u32, u32) {
    let (mut x, mut y) = (if turn.mirror { width - 1 - x } else { x }, y);
    let (mut width, mut height) = (width, height);
    for _ in 0..turn.quarters {
        (x, y) = (height - 1 - y, x);
        (width, height) = (height, width);
    }
    let _ = (width, height);
    (x, y)
}

#[test]
fn a_turned_picture_comes_out_upright_without_its_tag() {
    let scratch = Scratch::new("wic-turned");
    let folder = scratch.path().to_owned();
    let stored = (3, 2);
    let pixels = paint(stored, patchwork);
    for tag in 1..=8_u16 {
        let source = folder.join(format!("tag{tag}.tiff"));
        let mut sample = Sample::new(Container::Tiff, stored, &pixels);
        sample.tag = Some(tag);
        write(&source, &sample);
        assert_eq!(read(&source).tag, Some(tag));

        let turn = Turn::from_tag(tag);
        for container in [Container::Png, Container::Tiff] {
            let seen = save_as(&source, container, |_| {});
            assert_eq!(seen.size, turn.apply(stored), "tag {tag}");
            assert!(matches!(seen.tag, None | Some(1)), "tag {tag}");
            for (x, y) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)] {
                let (to_x, to_y) = upright_position(turn, stored, (x, y));
                assert_eq!(seen.pixel(to_x, to_y), patchwork(x, y), "tag {tag}");
            }
        }
    }
}

#[test]
fn a_turned_jpeg_is_stood_upright_too() {
    let scratch = Scratch::new("wic-turned-jpeg");
    let folder = scratch.path().to_owned();
    let stored = (64, 32);
    // Blue on the left half, red on the right.
    let halves = |x: u32, _| {
        if x < 32 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    };
    let source = folder.join("photo.jpg");
    let pixels = paint(stored, halves);
    let mut sample = Sample::new(Container::Jpeg, stored, &pixels);
    sample.tag = Some(6);
    write(&source, &sample);

    let seen = save_as(&source, Container::Png, |_| {});
    assert_eq!(seen.size, (32, 64));
    // A quarter turn clockwise brings the left half to the top.
    assert!(close(seen.pixel(16, 8), [255, 0, 0, 255], 8));
    assert!(close(seen.pixel(16, 56), [0, 0, 255, 255], 8));
}

#[test]
fn a_picture_shrinks_to_fit_and_is_never_enlarged() {
    let scratch = Scratch::new("wic-fit");
    let folder = scratch.path().to_owned();
    let size = (40, 20);
    let halves = |x: u32, _| {
        if x < 20 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    };
    let pixels = paint(size, halves);
    let source = folder.join("wide.png");
    write(&source, &Sample::new(Container::Png, size, &pixels));

    let small = save_as(&source, Container::Png, |picture| {
        picture.fit_within((10, 10))
    });
    assert_eq!(small.size, (10, 5));
    assert!(close(small.pixel(1, 2), [255, 0, 0, 255], 4));
    assert!(close(small.pixel(8, 2), [0, 0, 255, 255], 4));
    let same = save_as(&source, Container::Png, |picture| {
        picture.fit_within((400, 400))
    });
    assert!(same.bgra == pixels);

    // The bounds are for the upright picture, not for the stored one.
    let turned = folder.join("turned.tiff");
    let mut sample = Sample::new(Container::Tiff, size, &pixels);
    sample.tag = Some(6);
    write(&turned, &sample);
    let tall = save_as(&turned, Container::Png, |picture| {
        picture.fit_within((10, 10))
    });
    assert_eq!(tall.size, (5, 10));
    assert!(close(tall.pixel(2, 1), [255, 0, 0, 255], 4));
    assert!(close(tall.pixel(2, 8), [0, 0, 255, 255], 4));
}

#[test]
fn shrinking_does_not_darken_the_edge_of_transparency() {
    let scratch = Scratch::new("wic-fit-alpha");
    let folder = scratch.path().to_owned();
    let size = (32, 32);
    // Solid white beside see-through black: a naive scaler mixes them to
    // grey along the border.
    let halves = |x: u32, _| if x < 16 { [255; 4] } else { [0; 4] };
    let source = folder.join("source.png");
    write(
        &source,
        &Sample::new(Container::Png, size, &paint(size, halves)),
    );
    let small = save_as(&source, Container::Png, |picture| {
        picture.fit_within((8, 8))
    });
    for x in 0..8 {
        let [blue, green, red, alpha] = small.pixel(x, 4);
        if alpha > 16 {
            assert!(
                blue > 235 && green > 235 && red > 235,
                "{x}: {blue} {green} {red} {alpha}"
            );
        }
    }
}
