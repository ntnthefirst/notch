//! Images drawn into an image in memory: what shows while a picture is
//! awaited, when it is there, and when another one takes its place.

use super::*;
use crate::dev::offscreen::{Offscreen, Pixel};
use crate::ui::{Env, Kit, Needs};

const SIZE: Size = Size::new(48.0, 48.0);
const PLACE: Rect = Rect::new(8.0, 8.0, 32.0, 32.0);
const COVER: Id = Id::new("cover");
const MIDDLE: (u32, u32) = (24, 24);
const CORNER: (u32, u32) = (8, 8);

/// A picture of one colour, given as blue, green, red.
fn plain(side: u32, bgr: [u8; 3]) -> Arc<Pixels> {
    let pixel = [bgr[0], bgr[1], bgr[2], 255];
    let bgra = pixel.repeat((side * side) as usize);
    Arc::new(Pixels::new(side, side, bgra).unwrap())
}

/// Draws one frame with `picture` in the place, and gives back what the
/// frame still asks for and the pixel at `at`.
fn frame(
    offscreen: &Offscreen,
    kit: &mut Kit,
    now: f64,
    image: Image<'_>,
    at: (u32, u32),
) -> (Needs, Pixel) {
    let target = offscreen.target(SIZE, 1.0).unwrap();
    let env = Env::dark(1.0, now);
    let (_, needs) = target
        .draw(|canvas| kit.paint(canvas, &env, |ui| ui.image(COVER, PLACE, image)))
        .unwrap();
    (needs, target.pixels().unwrap().get(at.0, at.1).unwrap())
}

fn stage() -> (Offscreen, Kit) {
    (Offscreen::new().unwrap(), Kit::new().unwrap())
}

#[test]
fn a_place_without_its_picture_is_a_quiet_surface_that_asks_for_nothing() {
    let (offscreen, mut kit) = stage();
    let waiting = Image::new("Hoes", Picture::Loading);
    let (needs, middle) = frame(&offscreen, &mut kit, 0.0, waiting, MIDDLE);
    assert!(needs.is_idle());
    assert!(middle.a > 0);
    let recorded = kit.frame().get(COVER).unwrap();
    assert_eq!(recorded.role, Role::Image);
    assert_eq!(kit.frame().name(recorded), "Hoes");
    // Round corners leave the corner of the place open.
    let (_, corner) = frame(&offscreen, &mut kit, 0.1, waiting, CORNER);
    assert_eq!(corner, Pixel::TRANSPARENT);
}

#[test]
fn a_picture_that_is_there_shows_at_once_with_round_corners() {
    let (offscreen, mut kit) = stage();
    let red = plain(32, [0, 0, 255]);
    let image = Image::new("Hoes", Picture::Ready(&red));
    let (needs, middle) = frame(&offscreen, &mut kit, 0.0, image, MIDDLE);
    assert!(needs.is_idle());
    assert_eq!((middle.r, middle.g, middle.b, middle.a), (255, 0, 0, 255));
    let (_, corner) = frame(&offscreen, &mut kit, 0.1, image, CORNER);
    assert_eq!(corner, Pixel::TRANSPARENT);
}

#[test]
fn a_picture_that_arrives_fades_in_and_then_rests() {
    let (offscreen, mut kit) = stage();
    let waiting = Image::new("Hoes", Picture::Loading);
    frame(&offscreen, &mut kit, 0.0, waiting, MIDDLE);
    let red = plain(32, [0, 0, 255]);
    let image = Image::new("Hoes", Picture::Ready(&red));
    let (needs, _) = frame(&offscreen, &mut kit, 1.0, image, MIDDLE);
    assert!(needs.animating);
    let (needs, middle) = frame(&offscreen, &mut kit, 9.0, image, MIDDLE);
    assert!(needs.is_idle());
    assert_eq!((middle.r, middle.g, middle.b), (255, 0, 0));
}

#[test]
fn another_picture_in_the_same_place_replaces_the_first() {
    let (offscreen, mut kit) = stage();
    let red = plain(32, [0, 0, 255]);
    let blue = plain(32, [255, 0, 0]);
    frame(
        &offscreen,
        &mut kit,
        0.0,
        Image::new("Hoes", Picture::Ready(&red)),
        MIDDLE,
    );
    let image = Image::new("Hoes", Picture::Ready(&blue));
    let (_, middle) = frame(&offscreen, &mut kit, 0.1, image, MIDDLE);
    assert_eq!((middle.r, middle.g, middle.b), (0, 0, 255));
    assert_eq!(kit.pictures(), 1);
    // After letting go of everything, the picture is handed over again.
    kit.release();
    assert_eq!(kit.pictures(), 0);
    let (_, middle) = frame(&offscreen, &mut kit, 0.2, image, MIDDLE);
    assert_eq!((middle.r, middle.g, middle.b), (0, 0, 255));
}

#[test]
fn a_picture_drawn_much_smaller_keeps_all_its_pixels_in_the_average() {
    // Eight times as large as its place, in stripes that sampling alone
    // would land between: two white, four black, two white.
    let side = 8 * PLACE.width() as u32;
    let stripe = [255_u8, 255, 0, 0, 0, 0, 255, 255];
    let bgra: Vec<u8> = (0..side * side)
        .flat_map(|index| {
            let value = stripe[(index % side) as usize % stripe.len()];
            [value, value, value, 255]
        })
        .collect();
    let stripes = Arc::new(Pixels::new(side, side, bgra).unwrap());
    let (offscreen, mut kit) = stage();
    let image = Image::new("Strepen", Picture::Ready(&stripes)).radius(0.0);
    let (_, middle) = frame(&offscreen, &mut kit, 0.0, image, MIDDLE);
    assert!((125..=131).contains(&middle.r), "{middle:?}");
    assert_eq!((middle.g, middle.b), (middle.r, middle.r));
}
