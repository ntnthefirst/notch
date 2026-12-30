//! Making a picture smaller before it is drawn much smaller than it is.
//!
//! Drawn at less than half its size, a picture would lose most of its
//! pixels to the few that happen to be sampled, and look gritty. Halved
//! first, every pixel that is left stands for all the pixels it replaces.

use crate::platform::bitmap::Pixels;

const CHANNELS: usize = 4;

/// How many times a picture of `from` pixels across can be halved and
/// still have at least the `to` pixels it is drawn across.
pub(super) fn halvings(from: f32, to: f32) -> u32 {
    if !(from.is_finite() && to.is_finite()) || to <= 0.0 {
        return 0;
    }
    let mut times = 0;
    let mut left = from;
    while left / 2.0 >= to {
        left /= 2.0;
        times += 1;
    }
    times
}

/// The picture at half its width and height: every pixel is the average
/// of the four it replaces. Nothing when it is less than two pixels wide
/// or high.
pub(super) fn halved(pixels: &Pixels) -> Option<Pixels> {
    let (width, height) = (pixels.width() / 2, pixels.height() / 2);
    let stride = pixels.width() as usize * CHANNELS;
    let mut small = Vec::with_capacity(width as usize * height as usize * CHANNELS);
    // Two rows at a time, and of each two pixels at a time. A row or a
    // column that is left over at the end has no partner and is left out.
    for rows in pixels.bytes().chunks_exact(2 * stride) {
        let (upper, lower) = rows.split_at(stride);
        let pairs = upper
            .chunks_exact(2 * CHANNELS)
            .zip(lower.chunks_exact(2 * CHANNELS));
        for (above, below) in pairs {
            let (first, second) = above.split_at(CHANNELS);
            let (third, fourth) = below.split_at(CHANNELS);
            let four = first.iter().zip(second).zip(third.iter().zip(fourth));
            for ((a, b), (c, d)) in four {
                let sum = u16::from(*a) + u16::from(*b) + u16::from(*c) + u16::from(*d);
                // Rounded to the nearest; the sum of four bytes plus two
                // is at most 1022, so a quarter of it fits a byte.
                small.push(u8::try_from((sum + 2) / 4).unwrap_or(u8::MAX));
            }
        }
    }
    Pixels::new(width, height, small)
}

/// The picture halved `times` times, or as often as it can be. Nothing
/// when it is not halved at all: then the picture itself is what to draw.
pub(super) fn shrunk(pixels: &Pixels, times: u32) -> Option<Pixels> {
    let mut small = None;
    for _ in 0..times {
        match halved(small.as_ref().unwrap_or(pixels)) {
            Some(smaller) => small = Some(smaller),
            None => break,
        }
    }
    small
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(width: u32, height: u32, values: &[u8]) -> Pixels {
        let bgra: Vec<u8> = values.iter().flat_map(|value| [*value; 4]).collect();
        Pixels::new(width, height, bgra).unwrap()
    }

    #[test]
    fn a_picture_is_halved_while_it_stays_at_least_as_large_as_drawn() {
        assert_eq!(halvings(100.0, 100.0), 0);
        assert_eq!(halvings(199.0, 100.0), 0);
        assert_eq!(halvings(200.0, 100.0), 1);
        assert_eq!(halvings(1000.0, 100.0), 3);
        // A picture that is enlarged is left as it is.
        assert_eq!(halvings(40.0, 100.0), 0);
        assert_eq!(halvings(100.0, 0.0), 0);
        assert_eq!(halvings(f32::NAN, 10.0), 0);
        assert_eq!(halvings(f32::INFINITY, 10.0), 0);
    }

    #[test]
    fn every_pixel_becomes_the_average_of_four() {
        let picture = grey(4, 2, &[0, 100, 10, 10, 200, 100, 10, 12]);
        let small = halved(&picture).unwrap();
        assert_eq!((small.width(), small.height()), (2, 1));
        // 400 / 4, and 42 / 4 rounded to the nearest.
        assert_eq!(small.bytes(), [[100; 4], [11; 4]].concat());
    }

    #[test]
    fn an_odd_row_or_column_at_the_end_is_left_out() {
        let picture = grey(3, 3, &[8, 8, 99, 8, 8, 99, 99, 99, 99]);
        let small = halved(&picture).unwrap();
        assert_eq!((small.width(), small.height()), (1, 1));
        assert_eq!(small.bytes(), [8; 4]);
    }

    #[test]
    fn colours_stay_within_their_alpha() {
        // Blue, green, red, alpha: one opaque white pixel among three
        // that are fully transparent.
        let mut bgra = vec![255; 4];
        bgra.extend([0; 12]);
        let small = halved(&Pixels::new(2, 2, bgra).unwrap()).unwrap();
        assert_eq!(small.bytes(), [64; 4]);
    }

    #[test]
    fn a_picture_is_never_halved_to_nothing() {
        let line = grey(4, 1, &[1, 2, 3, 4]);
        assert!(halved(&line).is_none());
        assert!(shrunk(&line, 3).is_none());
        let square = grey(4, 4, &[50; 16]);
        assert!(shrunk(&square, 0).is_none());
        let once = shrunk(&square, 1).unwrap();
        assert_eq!((once.width(), once.height()), (2, 2));
        // Two halvings are possible, the third is not.
        let small = shrunk(&square, 9).unwrap();
        assert_eq!((small.width(), small.height()), (1, 1));
        assert_eq!(small.bytes(), [50; 4]);
    }
}
