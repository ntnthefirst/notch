//! The brush: numbers that look random, soft shapes, and the way from a
//! colour per point to a picture.

use crate::platform::bitmap::Pixels;
use crate::theme::Color;
use crate::theme::sample::{GRAIN, SOFT_EDGE};

/// Makes the grain differ from whatever else was drawn from the same seed.
const GRAIN_SALT: u64 = 0x6772_6169;
/// The steps of SplitMix64.
const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
const MIX_1: u64 = 0xBF58_476D_1CE4_E5B9;
const MIX_2: u64 = 0x94D0_49BB_1331_11EB;
/// How many bits of a draw become a number between 0 and 1: as many as a
/// `f32` holds exactly.
const UNIT_BITS: u32 = 24;

/// Numbers that look random and are the same on every run.
pub(super) struct Rng(u64);

impl Rng {
    pub(super) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(STEP);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(MIX_1);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(MIX_2);
        mixed ^ (mixed >> 31)
    }

    /// From 0 up to but not including 1.
    pub(super) fn unit(&mut self) -> f32 {
        (self.next() >> (u64::BITS - UNIT_BITS)) as f32 / (1_u32 << UNIT_BITS) as f32
    }

    pub(super) fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

/// The colour `part` of the way from one colour to another.
pub(super) fn mix(from: Color, to: Color, part: f32) -> Color {
    let part = part.clamp(0.0, 1.0);
    let channel = |from: f32, to: f32| from + (to - from) * part;
    Color {
        r: channel(from.r, to.r),
        g: channel(from.g, to.g),
        b: channel(from.b, to.b),
        a: 1.0,
    }
}

/// Rises smoothly from 0 at `from` to 1 at `to`.
pub(super) fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// How much of a point lies below a line at height `edge`, with a soft
/// edge: 0 above it, 1 below it.
pub(super) fn below(edge: f32, y: f32) -> f32 {
    smooth(edge - SOFT_EDGE, edge + SOFT_EDGE, y)
}

pub(super) fn distance((x, y): (f32, f32), (to_x, to_y): (f32, f32)) -> f32 {
    (x - to_x).hypot(y - to_y)
}

/// How much of a point lies inside a disc, with a soft edge.
pub(super) fn disc(point: (f32, f32), centre: (f32, f32), radius: f32) -> f32 {
    1.0 - below(radius, distance(point, centre))
}

/// How much of a point lies inside a box with rounded corners, given by
/// its centre and half its width and height.
pub(super) fn slab(
    (x, y): (f32, f32),
    (centre_x, centre_y): (f32, f32),
    (half_width, half_height): (f32, f32),
    corner: f32,
) -> f32 {
    let outside_x = ((x - centre_x).abs() - (half_width - corner)).max(0.0);
    let outside_y = ((y - centre_y).abs() - (half_height - corner)).max(0.0);
    1.0 - below(corner, outside_x.hypot(outside_y))
}

/// Paints a picture: `shade` gives the colour at a point. Both coordinates
/// start at 0 in the top left corner; `y` ends at 1 and `x` at the width
/// divided by the height, so that a circle stays round. A fine grain goes
/// over everything.
pub(super) fn paint(
    width: u32,
    height: u32,
    seed: u64,
    shade: impl Fn((f32, f32)) -> Color,
) -> Option<Pixels> {
    let mut grain = Rng::new(seed ^ GRAIN_SALT);
    let mut bgra = Vec::with_capacity(width as usize * height as usize * 4);
    for row in 0..height {
        for column in 0..width {
            let x = (column as f32 + 0.5) / height as f32;
            let y = (row as f32 + 0.5) / height as f32;
            let colour = shade((x, y));
            let lift = (grain.unit() - 0.5) * 2.0 * GRAIN;
            let byte = |channel: f32| ((channel + lift).clamp(0.0, 1.0) * 255.0).round() as u8;
            bgra.extend([byte(colour.b), byte(colour.g), byte(colour.r), u8::MAX]);
        }
    }
    Pixels::new(width, height, bgra)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_numbers() {
        let draw = |seed: u64| {
            let mut rng = Rng::new(seed);
            [rng.unit(), rng.unit(), rng.unit()]
        };
        assert_eq!(draw(7), draw(7));
        assert_ne!(draw(7), draw(8));
        let mut rng = Rng::new(1);
        for _ in 0..1_000 {
            assert!((0.0..1.0).contains(&rng.unit()));
            assert!((2.0..3.0).contains(&rng.between(2.0, 3.0)));
        }
    }

    #[test]
    fn shapes_are_full_inside_and_empty_outside() {
        let centre = (0.5, 0.5);
        assert_eq!(disc(centre, centre, 0.2), 1.0);
        assert_eq!(disc((0.9, 0.9), centre, 0.2), 0.0);
        assert_eq!(slab(centre, centre, (0.3, 0.2), 0.05), 1.0);
        assert_eq!(slab((0.5, 0.9), centre, (0.3, 0.2), 0.05), 0.0);
        assert_eq!(below(0.5, 0.1), 0.0);
        assert_eq!(below(0.5, 0.9), 1.0);
        assert_eq!(smooth(0.0, 1.0, 0.5), 0.5);
    }

    #[test]
    fn a_colour_mixes_towards_another() {
        let (black, white) = (Color::rgb(0, 0, 0), Color::rgb(255, 255, 255));
        assert_eq!(mix(black, white, 0.0), black);
        assert_eq!(mix(black, white, 2.0), white);
        assert_eq!(mix(black, white, 0.5).g, 0.5);
    }

    #[test]
    fn a_picture_has_its_size_and_no_transparency() {
        let picture = paint(6, 4, 1, |_| Color::rgb(10, 20, 30)).unwrap();
        assert_eq!((picture.width(), picture.height()), (6, 4));
        assert!(picture.bytes().chunks_exact(4).all(|pixel| pixel[3] == 255));
        assert!(paint(0, 4, 1, |_| Color::rgb(0, 0, 0)).is_none());
    }
}
