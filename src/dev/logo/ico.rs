//! The icon file format, written byte by byte. Pure: bytes in, bytes out.
//!
//! An icon file holds pictures of the same thing, one per size, and
//! Windows picks the one that fits. Sizes below 256 are stored as plain
//! bitmaps, which every reader understands. The 256 size is stored as PNG,
//! which keeps the file small.

/// Largest side a picture in an icon file can have.
pub const MAX_SIDE: u32 = 256;

const FILE_HEADER: usize = 6;
const DIRECTORY_ENTRY: usize = 16;
const BITMAP_HEADER: u32 = 40;
const BYTES_PER_PIXEL: usize = 4;
const BITS_PER_PIXEL: u16 = 32;
/// The file type that says icon and not cursor.
const ICON: u16 = 1;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// One picture of an icon file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    side: u32,
    image: Vec<u8>,
}

impl Entry {
    /// A picture stored as a bitmap. `bgra` holds `side` rows of `side`
    /// pixels, top row first, each as blue, green, red and alpha, with the
    /// colour not scaled by the alpha. `None` when the size is not one an
    /// icon can have or the pixels do not fill it.
    pub fn bitmap(side: u32, bgra: &[u8]) -> Option<Self> {
        let pixels = side as usize * side as usize;
        if !usable(side) || bgra.len() != pixels * BYTES_PER_PIXEL {
            return None;
        }
        Some(Self {
            side,
            image: bitmap_image(side, bgra),
        })
    }

    /// A picture stored as a PNG file. `None` when the size is not one an
    /// icon can have or the bytes are not a PNG file.
    pub fn png(side: u32, png: Vec<u8>) -> Option<Self> {
        (usable(side) && png.starts_with(&PNG_SIGNATURE)).then_some(Self { side, image: png })
    }

    pub fn side(&self) -> u32 {
        self.side
    }
}

fn usable(side: u32) -> bool {
    (1..=MAX_SIDE).contains(&side)
}

/// The icon file that holds `entries`, in the order given. `None` when
/// there are more pictures or bytes than the format can count.
pub fn write(entries: &[Entry]) -> Option<Vec<u8>> {
    let count = u16::try_from(entries.len()).ok()?;
    let mut out = Vec::new();
    put_u16(&mut out, 0);
    put_u16(&mut out, ICON);
    put_u16(&mut out, count);
    let mut offset = FILE_HEADER + DIRECTORY_ENTRY * entries.len();
    for entry in entries {
        // The field is one byte, and a zero in it means 256.
        let side = (entry.side % MAX_SIDE) as u8;
        out.extend([side, side, 0, 0]);
        put_u16(&mut out, 1);
        put_u16(&mut out, BITS_PER_PIXEL);
        put_u32(&mut out, u32::try_from(entry.image.len()).ok()?);
        put_u32(&mut out, u32::try_from(offset).ok()?);
        offset += entry.image.len();
    }
    for entry in entries {
        out.extend(&entry.image);
    }
    Some(out)
}

/// A bitmap as an icon file holds it: a header, the rows bottom first, and
/// then a mask of one bit per pixel.
fn bitmap_image(side: u32, bgra: &[u8]) -> Vec<u8> {
    let row = side as usize * BYTES_PER_PIXEL;
    // Mask rows are padded to a whole number of 32 bits.
    let mask_row = (side as usize).div_ceil(32) * 4;
    let body = (row + mask_row) * side as usize;
    let mut out = Vec::with_capacity(BITMAP_HEADER as usize + body);
    put_u32(&mut out, BITMAP_HEADER);
    put_u32(&mut out, side);
    // The height counts the picture and the mask below it.
    put_u32(&mut out, side * 2);
    put_u16(&mut out, 1);
    put_u16(&mut out, BITS_PER_PIXEL);
    // No compression, then the size of the body. The four fields after
    // that (resolution and palette) mean nothing for an icon.
    put_u32(&mut out, 0);
    put_u32(&mut out, body as u32);
    out.extend([0; 16]);
    for line in bgra.chunks_exact(row).rev() {
        out.extend(line);
    }
    for line in bgra.chunks_exact(row).rev() {
        out.extend(mask_line(line, mask_row));
    }
    out
}

/// One row of the mask. A set bit hides its pixel. Readers that know alpha
/// ignore the mask, and older ones need it to cut the shape out.
fn mask_line(line: &[u8], length: usize) -> Vec<u8> {
    let mut bits = vec![0_u8; length];
    for (x, pixel) in line.chunks_exact(BYTES_PER_PIXEL).enumerate() {
        let hidden = pixel.last() == Some(&0);
        if let (true, Some(byte)) = (hidden, bits.get_mut(x / 8)) {
            *byte |= 0x80 >> (x % 8);
        }
    }
    bits
}

fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend(value.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAR: [u8; 4] = [0, 0, 0, 0];
    const RED: [u8; 4] = [0, 0, 255, 255];
    const BLUE: [u8; 4] = [255, 0, 0, 255];

    fn u16_at(bytes: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
    }

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    /// Two by two: red and clear on top, blue and blue below.
    fn two_by_two() -> Entry {
        let pixels = [RED, CLEAR, BLUE, BLUE].concat();
        Entry::bitmap(2, &pixels).unwrap()
    }

    fn png(length: usize) -> Vec<u8> {
        let mut bytes = PNG_SIGNATURE.to_vec();
        bytes.resize(length, 7);
        bytes
    }

    #[test]
    fn the_file_starts_with_the_number_of_pictures() {
        let file = write(&[two_by_two(), two_by_two()]).unwrap();
        assert_eq!(u16_at(&file, 0), 0);
        assert_eq!(u16_at(&file, 2), 1);
        assert_eq!(u16_at(&file, 4), 2);
    }

    #[test]
    fn each_picture_is_listed_with_its_size_and_place() {
        let entries = [two_by_two(), Entry::png(256, png(100)).unwrap()];
        let file = write(&entries).unwrap();
        let first = FILE_HEADER;
        let second = FILE_HEADER + DIRECTORY_ENTRY;
        let images = FILE_HEADER + 2 * DIRECTORY_ENTRY;
        // Header, two rows of two pixels, two mask rows of four bytes.
        let bitmap = 40 + 16 + 8;
        assert_eq!(&file[first..first + 4], &[2, 2, 0, 0]);
        assert_eq!(u16_at(&file, first + 4), 1);
        assert_eq!(u16_at(&file, first + 6), 32);
        assert_eq!(u32_at(&file, first + 8), bitmap);
        assert_eq!(u32_at(&file, first + 12) as usize, images);
        // 256 does not fit in a byte and is written as zero.
        assert_eq!(&file[second..second + 2], &[0, 0]);
        assert_eq!(u32_at(&file, second + 8), 100);
        assert_eq!(u32_at(&file, second + 12), images as u32 + bitmap);
        assert_eq!(file.len(), images + bitmap as usize + 100);
        assert!(file.ends_with(&png(100)));
    }

    #[test]
    fn a_bitmap_states_twice_its_height_and_stores_the_bottom_row_first() {
        let image = two_by_two().image;
        assert_eq!(u32_at(&image, 0), 40);
        assert_eq!(u32_at(&image, 4), 2);
        assert_eq!(u32_at(&image, 8), 4);
        assert_eq!(u16_at(&image, 12), 1);
        assert_eq!(u16_at(&image, 14), 32);
        assert_eq!(u32_at(&image, 16), 0);
        assert_eq!(u32_at(&image, 20), 24);
        assert_eq!(&image[40..48], [BLUE, BLUE].concat());
        assert_eq!(&image[48..56], [RED, CLEAR].concat());
    }

    #[test]
    fn the_mask_hides_exactly_the_clear_pixels() {
        let image = two_by_two().image;
        // Bottom row first: nothing hidden, then the second pixel hidden.
        assert_eq!(&image[56..60], &[0, 0, 0, 0]);
        assert_eq!(&image[60..64], &[0b0100_0000, 0, 0, 0]);
    }

    #[test]
    fn mask_rows_are_padded_to_whole_groups_of_32_bits() {
        let side = 40;
        let entry = Entry::bitmap(side, &vec![0; 40 * 40 * 4]).unwrap();
        assert_eq!(entry.image.len(), 40 + 40 * 40 * 4 + 40 * 8);
        assert!(
            entry
                .image
                .ends_with(&[0xff, 0xff, 0xff, 0xff, 0xff, 0, 0, 0])
        );
    }

    #[test]
    fn pictures_that_cannot_be_in_an_icon_are_refused() {
        assert_eq!(Entry::bitmap(0, &[]), None);
        assert_eq!(Entry::bitmap(2, &[0; 15]), None);
        assert_eq!(Entry::bitmap(257, &vec![0; 257 * 257 * 4]), None);
        assert_eq!(Entry::png(257, png(20)), None);
        assert_eq!(Entry::png(256, vec![1, 2, 3]), None);
        assert_eq!(Entry::png(64, png(20)).map(|entry| entry.side()), Some(64));
    }
}
