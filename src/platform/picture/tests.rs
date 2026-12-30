use super::*;
use crate::platform::hglobal;

const LIMITS: ReadLimits = ReadLimits {
    max_bytes: 1_000_000,
    max_pixels: 100_000,
    max_files: 10,
};

/// Pixels of an opaque picture, top row first, something else in each.
fn pixels(width: u32, height: u32) -> Vec<u8> {
    (0..width * height)
        .flat_map(|at| {
            [
                (at * 3) as u8,
                (at / width * 11) as u8,
                (at % width) as u8,
                255,
            ]
        })
        .collect()
}

/// The pixels as a bitmap of 32 bits, the way the app writes one.
fn bitmap_of(width: u32, height: u32, bgra: &[u8]) -> Vec<u8> {
    let mut bitmap = vec![0_u8; dib::byte_len(width, height).unwrap()];
    bitmap[..dib::HEADER_LEN].copy_from_slice(&dib::header(width, height).unwrap());
    dib::place_rows(&mut bitmap, width, height, 0, bgra);
    bitmap
}

fn png_of(width: u32, height: u32, bgra: &[u8]) -> Vec<u8> {
    let codec = Codec::new().unwrap();
    let mut writer = codec.writer(width, height).unwrap();
    writer.rows(bgra).unwrap();
    writer.finish().unwrap()
}

fn decoded(png: &[u8]) -> (u32, u32, Vec<u8>) {
    let codec = Codec::new().unwrap();
    let reader = codec.open(png).unwrap();
    let (width, height) = (reader.width(), reader.height());
    let mut bgra = vec![0_u8; (width * height) as usize * BYTES_PER_PIXEL];
    reader.rows(0, &mut bgra).unwrap();
    (width, height, bgra)
}

fn as_bitmap(bytes: Vec<u8>) -> Undeveloped {
    Undeveloped {
        form: PictureForm::Dib,
        bytes,
    }
}

fn as_png(bytes: Vec<u8>) -> Undeveloped {
    Undeveloped {
        form: PictureForm::Png,
        bytes,
    }
}

#[test]
fn a_bitmap_is_kept_as_a_png_file_of_the_same_pixels() {
    // Taller than one strip, and not a whole number of strips.
    let (width, height) = (31, PICTURE_STRIP_ROWS * 2 + 7);
    let bgra = pixels(width, height);
    let picture = develop(as_bitmap(bitmap_of(width, height, &bgra)), &LIMITS).unwrap();
    assert_eq!((picture.width, picture.height), (width, height));
    assert_eq!(decoded(&picture.png), (width, height, bgra));
    assert!(wire::png_extent(&picture.png).is_some());
}

#[test]
fn a_png_file_is_kept_as_it_came() {
    let (width, height) = (20, 150);
    let file = png_of(width, height, &pixels(width, height));
    let picture = develop(as_png(file.clone()), &LIMITS).unwrap();
    assert_eq!((picture.width, picture.height), (width, height));
    assert_eq!(picture.png, file);
}

#[test]
fn the_same_picture_has_one_fingerprint_however_it_was_packed() {
    let (width, height) = (40, 70);
    let bgra = pixels(width, height);
    let from_bitmap = develop(as_bitmap(bitmap_of(width, height, &bgra)), &LIMITS).unwrap();
    let from_png = develop(as_png(png_of(width, height, &bgra)), &LIMITS).unwrap();
    assert_eq!(from_bitmap.fingerprint, from_png.fingerprint);
    // And again from the file that was kept.
    let again = develop(as_png(from_bitmap.png), &LIMITS).unwrap();
    assert_eq!(again.fingerprint, from_png.fingerprint);
}

#[test]
fn another_picture_has_another_fingerprint() {
    let (width, height) = (40, 70);
    let bgra = pixels(width, height);
    let mut changed = bgra.clone();
    changed[4 * 1_234] ^= 1;
    let print = |bgra: &[u8], width, height| {
        develop(as_bitmap(bitmap_of(width, height, bgra)), &LIMITS)
            .unwrap()
            .fingerprint
    };
    let original = print(&bgra, width, height);
    assert_ne!(original, print(&changed, width, height));
    // The same pixels in another shape are another picture.
    assert_ne!(original, print(&bgra, height, width));
}

#[test]
fn a_bitmap_without_alpha_is_kept_opaque() {
    let (width, height) = (3, 2);
    let mut bgra = pixels(width, height);
    for pixel in bgra.chunks_exact_mut(4) {
        pixel[3] = 0;
    }
    let picture = develop(as_bitmap(bitmap_of(width, height, &bgra)), &LIMITS).unwrap();
    assert_eq!(decoded(&picture.png).2, pixels(width, height));
}

#[test]
fn a_picture_with_too_many_pixels_is_not_developed() {
    let (width, height) = (500, 201);
    let bgra = pixels(width, height);
    let bitmap = as_bitmap(bitmap_of(width, height, &bgra));
    assert_eq!(develop(bitmap, &LIMITS).err(), Some(ReadError::TooLarge));
    let file = as_png(png_of(width, height, &bgra));
    assert_eq!(develop(file, &LIMITS).err(), Some(ReadError::TooLarge));
}

#[test]
fn a_picture_that_takes_too_many_bytes_is_not_kept() {
    let (width, height) = (64, 64);
    let bgra = pixels(width, height);
    let file = png_of(width, height, &bgra);
    let tight = ReadLimits {
        max_bytes: file.len() - 1,
        ..LIMITS
    };
    let exact = ReadLimits {
        max_bytes: file.len(),
        ..LIMITS
    };
    assert_eq!(
        develop(as_png(file.clone()), &tight).err(),
        Some(ReadError::TooLarge)
    );
    assert!(develop(as_png(file), &exact).is_ok());
    let small = ReadLimits {
        max_bytes: 50,
        ..LIMITS
    };
    let bitmap = as_bitmap(bitmap_of(width, height, &bgra));
    assert_eq!(develop(bitmap, &small).err(), Some(ReadError::TooLarge));
}

#[test]
fn what_is_no_picture_is_unreadable() {
    let unreadable = Some(ReadError::Unreadable);
    assert_eq!(develop(as_png(Vec::new()), &LIMITS).err(), unreadable);
    assert_eq!(develop(as_bitmap(Vec::new()), &LIMITS).err(), unreadable);
    let words = b"words that only look like a picture to nobody".to_vec();
    assert_eq!(develop(as_png(words.clone()), &LIMITS).err(), unreadable);
    assert_eq!(develop(as_bitmap(words), &LIMITS).err(), unreadable);
    // A file that ends half way.
    let file = png_of(8, 8, &pixels(8, 8));
    let half = file[..file.len() / 2].to_vec();
    assert_eq!(develop(as_png(half), &LIMITS).err(), unreadable);
    // A bitmap is no PNG file, and the other way round.
    let bitmap = bitmap_of(8, 8, &pixels(8, 8));
    assert_eq!(develop(as_png(bitmap), &LIMITS).err(), unreadable);
    assert_eq!(develop(as_bitmap(file), &LIMITS).err(), unreadable);
}

#[test]
fn a_kept_picture_goes_back_as_the_bitmap_it_came_from() {
    let (width, height) = (33, PICTURE_STRIP_ROWS + 5);
    let bgra = pixels(width, height);
    let bitmap = bitmap_of(width, height, &bgra);
    let picture = develop(as_bitmap(bitmap.clone()), &LIMITS).unwrap();
    let block = bitmap_block(&picture.png, LIMITS.max_pixels).unwrap();
    // SAFETY: the block is alive and owned here.
    let back = unsafe { hglobal::with_bytes(block.handle(), <[u8]>::to_vec) }.unwrap();
    assert_eq!(back[..bitmap.len()], bitmap[..]);
}

#[test]
fn a_bitmap_is_not_made_of_what_is_too_large_or_no_picture() {
    let (width, height) = (20, 20);
    let file = png_of(width, height, &pixels(width, height));
    assert!(bitmap_block(&file, 400).is_ok());
    assert!(bitmap_block(&file, 399).is_err());
    assert!(bitmap_block(b"no picture", 400).is_err());
    assert!(bitmap_block(&[], 400).is_err());
}
