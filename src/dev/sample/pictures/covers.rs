//! Album covers: five ways to fill a square, each in colours of its own.

use std::array;
use std::f32::consts::{PI, TAU};

use super::paint::{Rng, below, disc, distance, mix, paint, smooth};
use crate::platform::bitmap::Pixels;
use crate::theme::Color;
use crate::theme::sample::{COVER_PAINTS, Paints};

/// How many different covers there are.
pub const COVERS: usize = COVER_PAINTS.len();

/// Where the seeds of the covers start, so that no cover shares its
/// numbers with another kind of picture.
const SEED: u64 = 0xC0FE;

/// The sun of [`dusk`] and the bands of light on its water.
const SUN_RADIUS: f32 = 0.17;
const WATER_BANDS: f32 = 5.0;
const GLINT_WIDTH: f32 = 0.3;
/// How many rings of [`rings`] fit between its centre and a far corner.
const RING_COUNT: f32 = 7.0;
/// The rows of [`hills`], and the height at which the farthest one lies.
const HILL_ROWS: usize = 5;
const HILLS_TOP: f32 = 0.42;
const MOON_RADIUS: f32 = 0.07;
/// The fields of [`blocks`] along one side, and how far the quarter
/// circle in a field reaches.
const BLOCKS: f32 = 2.0;
const QUARTER_RADIUS: f32 = 0.9;
/// Which of the paints each field of [`blocks`] has: its ground,
/// then its quarter circle.
const BLOCK_COLOURS: [(usize, usize); 4] = [(3, 1), (2, 0), (0, 2), (1, 3)];
/// How strongly a lamp of [`lights`] colours the dark at its centre.
const LAMP_STRENGTH: f32 = 0.85;

/// The cover with this number as a square picture of `side` pixels. A
/// number always gives the same cover; past the last one they start again.
pub fn cover(number: usize, side: u32) -> Option<Pixels> {
    let style = number % COVERS;
    let paints = COVER_PAINTS.get(style)?;
    let seed = SEED + style as u64;
    match style {
        0 => dusk(side, seed, paints),
        1 => rings(side, seed, paints),
        2 => hills(side, seed, paints),
        3 => blocks(side, seed, paints),
        _ => lights(side, seed, paints),
    }
}

/// A low sun over water.
fn dusk(side: u32, seed: u64, &[deep, mid, bright, accent]: &Paints) -> Option<Pixels> {
    let mut rng = Rng::new(seed);
    let sun = (rng.between(0.35, 0.65), rng.between(0.40, 0.48));
    let horizon = rng.between(0.60, 0.68);
    paint(side, side, seed, |(x, y)| {
        let sky = mix(mid, bright, smooth(0.0, horizon, y));
        let sky = mix(sky, accent, disc((x, y), sun, SUN_RADIUS));
        // The water repeats the light in bands that widen towards the
        // viewer.
        let depth = ((y - horizon) / (1.0 - horizon)).max(0.0);
        let band = 0.5 - 0.5 * (depth.sqrt() * WATER_BANDS * TAU).cos();
        let under_sun = (1.0 - (x - sun.0).abs() / GLINT_WIDTH).max(0.0);
        let water = mix(deep, mid, 0.4 * band);
        let water = mix(water, accent, 0.6 * under_sun * band * (1.0 - depth));
        mix(sky, water, below(horizon, y))
    })
}

/// Rings around a point off the middle, like a ripple.
fn rings(side: u32, seed: u64, &[deep, mid, bright, accent]: &Paints) -> Option<Pixels> {
    let mut rng = Rng::new(seed);
    let centre = (rng.between(0.25, 0.4), rng.between(0.6, 0.75));
    paint(side, side, seed, |point| {
        let far = distance(point, centre);
        let wave = 0.5 - 0.5 * (far * RING_COUNT * TAU).cos();
        let ground = mix(deep, mid, smooth(0.0, 1.0, far));
        let lit = mix(accent, bright, smooth(0.1, 0.8, far));
        let fade = 1.0 - smooth(0.45, 1.1, far);
        mix(ground, lit, smooth(0.55, 0.8, wave) * fade)
    })
}

/// Rows of hills that fade into the distance, under a small moon.
fn hills(side: u32, seed: u64, &[deep, mid, bright, accent]: &Paints) -> Option<Pixels> {
    let mut rng = Rng::new(seed);
    let moon = (rng.between(0.6, 0.8), rng.between(0.16, 0.24));
    // For every row: where its waves start, how many there are, how high.
    let rows: [(f32, f32, f32); HILL_ROWS] = array::from_fn(|_| {
        (
            rng.between(0.0, TAU),
            rng.between(0.7, 1.6),
            rng.between(0.03, 0.06),
        )
    });
    paint(side, side, seed, |(x, y)| {
        let sky = mix(bright, accent, smooth(0.0, HILLS_TOP, y));
        let mut colour = mix(sky, accent, disc((x, y), moon, MOON_RADIUS));
        for (row, (start, waves, height)) in rows.iter().enumerate() {
            let near = row as f32 / (HILL_ROWS - 1) as f32;
            let base = HILLS_TOP + (1.0 - HILLS_TOP) * 0.8 * near;
            let top = base + height * (x * waves * TAU + start).sin();
            let shade = mix(mix(bright, mid, 0.6), deep, near);
            colour = mix(colour, shade, below(top, y));
        }
        colour
    })
}

/// Four fields, each with a quarter of a circle.
fn blocks(side: u32, seed: u64, paints: &Paints) -> Option<Pixels> {
    let mut rng = Rng::new(seed);
    let mut edge = || if rng.unit() < 0.5 { 0.0 } else { 1.0 };
    // The corner of each field its quarter circle turns around.
    let corners: [(f32, f32); 4] = array::from_fn(|_| (edge(), edge()));
    paint(side, side, seed, |(x, y)| {
        let column = (x * BLOCKS).floor().clamp(0.0, BLOCKS - 1.0);
        let row = (y * BLOCKS).floor().clamp(0.0, BLOCKS - 1.0);
        let field = (row * BLOCKS + column) as usize % BLOCK_COLOURS.len();
        let within = (x * BLOCKS - column, y * BLOCKS - row);
        let (ground, shape) = BLOCK_COLOURS[field];
        let quarter = disc(within, corners[field], QUARTER_RADIUS);
        mix(paints[ground], paints[shape], quarter)
    })
}

/// Three soft lamps in the dark.
fn lights(side: u32, seed: u64, &[deep, first, second, third]: &Paints) -> Option<Pixels> {
    let mut rng = Rng::new(seed);
    // For every lamp: its colour, where it hangs and how far it shines.
    let lamps: [(Color, (f32, f32), f32); 3] = [first, second, third].map(|colour| {
        let centre = (rng.between(0.15, 0.85), rng.between(0.15, 0.85));
        (colour, centre, rng.between(0.4, 0.65))
    });
    paint(side, side, seed, |point| {
        lamps.iter().fold(deep, |colour, (lamp, centre, reach)| {
            let glow = (1.0 - distance(point, *centre) / reach).max(0.0);
            // Brightest in the middle, gone at the edge, without a rim.
            let glow = (glow * PI / 2.0).sin().powi(2);
            mix(colour, *lamp, glow * LAMP_STRENGTH)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::sample::COVER_SIDE;

    #[test]
    fn every_cover_is_a_square_of_the_asked_size() {
        for number in 0..COVERS {
            let cover = cover(number, COVER_SIDE).unwrap();
            assert_eq!((cover.width(), cover.height()), (COVER_SIDE, COVER_SIDE));
        }
        assert_eq!(cover(0, 16).unwrap().width(), 16);
    }

    #[test]
    fn the_covers_differ_from_each_other() {
        let covers: Vec<Pixels> = (0..COVERS)
            .map(|number| cover(number, 32).unwrap())
            .collect();
        for (index, one) in covers.iter().enumerate() {
            for other in &covers[index + 1..] {
                assert_ne!(one, other);
            }
        }
    }

    #[test]
    fn numbers_past_the_last_cover_start_again() {
        assert_eq!(cover(COVERS, 24), cover(0, 24));
        assert_eq!(cover(COVERS + 3, 24), cover(3, 24));
    }
}
