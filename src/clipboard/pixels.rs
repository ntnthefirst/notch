//! The pictures of the history.
//!
//! A history item only names its picture. The pictures themselves live
//! here, as compressed files in memory, and go when the item that names
//! them goes. Nothing here can be written to disk.

use std::collections::HashMap;
use std::fmt;

use super::item::PixelHandle;

/// Bytes of one pixel: blue, green, red, alpha.
pub const BYTES_PER_PIXEL: usize = 4;

/// The compressed pictures of the history, by the name their item holds.
#[derive(Default)]
pub struct Store {
    pictures: HashMap<PixelHandle, Vec<u8>>,
}

impl Store {
    /// Keeps a picture under `handle`. The same picture copied again
    /// arrives under the same handle and takes the place of the first.
    pub fn insert(&mut self, handle: PixelHandle, png: Vec<u8>) {
        self.pictures.insert(handle, png);
    }

    /// The picture as a PNG file.
    pub fn get(&self, handle: PixelHandle) -> Option<&[u8]> {
        self.pictures.get(&handle).map(Vec::as_slice)
    }

    /// Frees a picture. Says whether it was there.
    pub fn remove(&mut self, handle: PixelHandle) -> bool {
        self.pictures.remove(&handle).is_some()
    }

    pub fn len(&self) -> usize {
        self.pictures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }

    /// Bytes all pictures together take.
    pub fn byte_size(&self) -> usize {
        self.pictures.values().map(Vec::len).sum()
    }
}

impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Store({} pictures)", self.pictures.len())
    }
}

/// Turns the pixels of a picture into one number, so that the same
/// picture is known again however it was packed. Not a secret and not
/// proof against someone who builds two pictures to collide: the worst
/// that gives is one history entry instead of two.
#[derive(Clone, Copy, Debug)]
pub struct Fingerprint {
    state: u64,
}

impl Fingerprint {
    /// An odd constant with its bits well spread, so that multiplying by
    /// it moves every input bit across the state.
    const MULTIPLIER: u64 = 0x9e37_79b9_7f4a_7c15;

    /// Starts from the size, so that the same pixels in another shape
    /// are another picture.
    pub fn new(width: u32, height: u32) -> Self {
        let mut fingerprint = Self { state: 0 };
        fingerprint.absorb(width);
        fingerprint.absorb(height);
        fingerprint
    }

    /// Takes in pixels, four bytes each, top row first. How the rows are
    /// divided over calls makes no difference.
    pub fn rows(&mut self, bgra: &[u8]) {
        for pixel in bgra.chunks_exact(BYTES_PER_PIXEL) {
            if let &[b, g, r, a] = pixel {
                self.absorb(u32::from_le_bytes([b, g, r, a]));
            }
        }
    }

    pub fn finish(self) -> u64 {
        // The last pixels only reached the high bits so far. Two more
        // rounds bring them down.
        let mut state = self.state;
        state ^= state >> 33;
        state = state.wrapping_mul(Self::MULTIPLIER);
        state ^= state >> 29;
        state
    }

    fn absorb(&mut self, value: u32) {
        self.state = (self.state ^ u64::from(value)).wrapping_mul(Self::MULTIPLIER);
        self.state ^= self.state >> 32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fingerprint(width: u32, height: u32, bgra: &[u8]) -> u64 {
        let mut fingerprint = Fingerprint::new(width, height);
        fingerprint.rows(bgra);
        fingerprint.finish()
    }

    fn noise(len: usize) -> Vec<u8> {
        let mut seed = 0x2545_f491_u32;
        (0..len)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as u8
            })
            .collect()
    }

    #[test]
    fn the_same_pixels_give_the_same_number() {
        let pixels = noise(4 * 6 * 5);
        assert_eq!(fingerprint(6, 5, &pixels), fingerprint(6, 5, &pixels));
    }

    #[test]
    fn how_the_rows_arrive_makes_no_difference() {
        let pixels = noise(4 * 8 * 8);
        let whole = fingerprint(8, 8, &pixels);
        for rows_at_a_time in [1, 3, 8] {
            let mut by_strip = Fingerprint::new(8, 8);
            for strip in pixels.chunks(4 * 8 * rows_at_a_time) {
                by_strip.rows(strip);
            }
            assert_eq!(by_strip.finish(), whole, "{rows_at_a_time} rows");
        }
    }

    #[test]
    fn one_changed_channel_gives_another_number() {
        let pixels = noise(4 * 16 * 16);
        let original = fingerprint(16, 16, &pixels);
        for at in [0, 1, 2, 3, 511, pixels.len() - 1] {
            let mut changed = pixels.clone();
            changed[at] ^= 1;
            assert_ne!(fingerprint(16, 16, &changed), original, "byte {at}");
        }
    }

    #[test]
    fn the_same_pixels_in_another_shape_are_another_picture() {
        let pixels = noise(4 * 12);
        let shapes = [(12, 1), (1, 12), (6, 2), (2, 6), (4, 3), (3, 4)];
        let numbers: Vec<u64> = shapes
            .iter()
            .map(|&(width, height)| fingerprint(width, height, &pixels))
            .collect();
        for (at, number) in numbers.iter().enumerate() {
            assert!(!numbers[..at].contains(number), "{:?}", shapes[at]);
        }
    }

    #[test]
    fn plain_pictures_of_different_colours_and_sizes_differ() {
        let mut numbers = Vec::new();
        for side in [1_u32, 2, 3, 64] {
            for colour in [[0_u8, 0, 0, 0], [0, 0, 0, 255], [255, 255, 255, 255]] {
                let pixels = colour.repeat((side * side) as usize);
                numbers.push(fingerprint(side, side, &pixels));
            }
        }
        for (at, number) in numbers.iter().enumerate() {
            assert!(!numbers[..at].contains(number), "picture {at}");
        }
    }

    #[test]
    fn a_picture_is_kept_until_it_is_removed() {
        let mut store = Store::default();
        assert!(store.is_empty());
        store.insert(PixelHandle(1), vec![1, 2, 3]);
        store.insert(PixelHandle(2), vec![4; 10]);
        assert_eq!(store.get(PixelHandle(1)), Some(&[1, 2, 3][..]));
        assert_eq!((store.len(), store.byte_size()), (2, 13));
        assert!(store.remove(PixelHandle(1)));
        assert!(!store.remove(PixelHandle(1)));
        assert_eq!(store.get(PixelHandle(1)), None);
        assert_eq!((store.len(), store.byte_size()), (1, 10));
    }

    #[test]
    fn the_same_picture_again_takes_the_place_of_the_first() {
        let mut store = Store::default();
        store.insert(PixelHandle(7), vec![0; 100]);
        store.insert(PixelHandle(7), vec![0; 60]);
        assert_eq!((store.len(), store.byte_size()), (1, 60));
    }

    #[test]
    fn debug_output_shows_a_count_only() {
        let mut store = Store::default();
        store.insert(PixelHandle(7), b"geheim".to_vec());
        assert_eq!(format!("{store:?}"), "Store(1 pictures)");
    }
}
