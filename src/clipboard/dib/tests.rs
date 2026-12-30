use super::*;

const MAX: usize = 1_000_000;

/// The plain header of a bitmap, with what the tests vary filled in.
fn plain_header(width: i32, height: i32, bits: u16, compression: u32) -> Vec<u8> {
    let mut bytes = vec![0_u8; HEADER_LEN];
    bytes[..4].copy_from_slice(&(HEADER_LEN as u32).to_le_bytes());
    bytes[WIDTH_AT..WIDTH_AT + 4].copy_from_slice(&width.to_le_bytes());
    bytes[HEIGHT_AT..HEIGHT_AT + 4].copy_from_slice(&height.to_le_bytes());
    bytes[PLANES_AT..PLANES_AT + 2].copy_from_slice(&1_u16.to_le_bytes());
    bytes[BITS_AT..BITS_AT + 2].copy_from_slice(&bits.to_le_bytes());
    bytes[COMPRESSION_AT..COMPRESSION_AT + 4].copy_from_slice(&compression.to_le_bytes());
    bytes
}

/// A newer header of `len` bytes with the four masks inside.
fn masked_header(len: usize, width: i32, height: i32, masks: [u32; 4]) -> Vec<u8> {
    let mut bytes = plain_header(width, height, 32, COMPRESSION_MASKS);
    bytes.resize(len, 0);
    bytes[..4].copy_from_slice(&(len as u32).to_le_bytes());
    for (at, mask) in masks.into_iter().enumerate() {
        let start = RED_MASK_AT + at * 4;
        bytes[start..start + 4].copy_from_slice(&mask.to_le_bytes());
    }
    bytes
}

/// Every row of a bitmap as the app reads it, top row first.
fn read(dib: &Dib<'_>) -> Vec<u8> {
    let row_len = dib.width() as usize * BYTES_PER_PIXEL;
    let mut all = vec![0xee_u8; row_len * dib.height() as usize];
    for (y, out) in all.chunks_exact_mut(row_len).enumerate() {
        dib.row(y as u32, out);
    }
    all
}

fn parsed(block: &[u8]) -> Vec<u8> {
    read(&Dib::parse(block, MAX).unwrap().without_unused_alpha())
}

#[test]
fn rows_of_24_bits_come_out_top_first_and_opaque() {
    let mut block = plain_header(3, 2, 24, COMPRESSION_NONE);
    // Bottom row first, each row padded to twelve bytes.
    block.extend([1, 2, 3, 4, 5, 6, 7, 8, 9, 0xaa, 0xaa, 0xaa]);
    block.extend([11, 12, 13, 14, 15, 16, 17, 18, 19, 0xbb, 0xbb, 0xbb]);
    let dib = Dib::parse(&block, MAX).unwrap();
    assert_eq!((dib.width(), dib.height()), (3, 2));
    assert_eq!(
        read(&dib),
        [
            11, 12, 13, 255, 14, 15, 16, 255, 17, 18, 19, 255, // top
            1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, // bottom
        ]
    );
}

#[test]
fn a_fourth_byte_that_is_zero_everywhere_is_not_alpha() {
    let mut block = plain_header(2, 1, 32, COMPRESSION_NONE);
    block.extend([10, 20, 30, 0, 40, 50, 60, 0]);
    assert_eq!(parsed(&block), [10, 20, 30, 255, 40, 50, 60, 255]);
}

#[test]
fn until_it_is_looked_for_the_fourth_byte_counts_as_alpha() {
    let mut block = plain_header(1, 1, 32, COMPRESSION_NONE);
    block.extend([10, 20, 30, 0]);
    assert_eq!(read(&Dib::parse(&block, MAX).unwrap()), [10, 20, 30, 0]);
}

#[test]
fn a_fourth_byte_that_is_used_is_alpha() {
    let mut block = plain_header(2, 1, 32, COMPRESSION_NONE);
    block.extend([10, 20, 30, 0, 40, 50, 60, 128]);
    assert_eq!(parsed(&block), [10, 20, 30, 0, 40, 50, 60, 128]);
}

#[test]
fn a_negative_height_means_top_row_first() {
    let mut block = plain_header(1, -2, 32, COMPRESSION_NONE);
    block.extend([1, 1, 1, 255, 2, 2, 2, 255]);
    let dib = Dib::parse(&block, MAX).unwrap();
    assert_eq!(dib.height(), 2);
    assert_eq!(read(&dib), [1, 1, 1, 255, 2, 2, 2, 255]);
}

#[test]
fn masks_after_a_plain_header_say_where_the_colours_are() {
    let mut block = plain_header(1, 1, 32, COMPRESSION_MASKS);
    // Red in the lowest byte: the pixel is stored red, green, blue.
    for mask in [0x0000_00ff_u32, 0x0000_ff00, 0x00ff_0000] {
        block.extend(mask.to_le_bytes());
    }
    block.extend([200, 100, 50, 77]);
    assert_eq!(parsed(&block), [50, 100, 200, 77]);
}

#[test]
fn the_usual_masks_read_like_no_masks() {
    let mut block = plain_header(1, 1, 32, COMPRESSION_MASKS);
    for mask in [0x00ff_0000_u32, 0x0000_ff00, 0x0000_00ff] {
        block.extend(mask.to_le_bytes());
    }
    block.extend([1, 2, 3, 0]);
    assert_eq!(parsed(&block), [1, 2, 3, 255]);
}

#[test]
fn a_newer_header_holds_its_masks_inside() {
    let masks = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000];
    for len in [HEADER_V4_LEN, HEADER_V5_LEN] {
        let mut block = masked_header(len, 1, 1, masks);
        block.extend([9, 8, 7, 100]);
        assert_eq!(parsed(&block), [9, 8, 7, 100], "header of {len}");
    }
}

#[test]
fn a_newer_header_without_an_alpha_mask_is_opaque() {
    let masks = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0];
    let mut block = masked_header(HEADER_V5_LEN, 1, 1, masks);
    block.extend([9, 8, 7, 100]);
    assert_eq!(parsed(&block), [9, 8, 7, 255]);
}

#[test]
fn a_palette_before_the_rows_is_skipped() {
    let mut block = plain_header(1, 1, 24, COMPRESSION_NONE);
    block[PALETTE_COUNT_AT..PALETTE_COUNT_AT + 4].copy_from_slice(&2_u32.to_le_bytes());
    block.extend([0xcc; 8]);
    block.extend([5, 6, 7, 0]);
    assert_eq!(parsed(&block), [5, 6, 7, 255]);
}

#[test]
fn a_block_may_be_longer_than_the_bitmap() {
    let mut block = plain_header(1, 1, 32, COMPRESSION_NONE);
    block.extend([5, 6, 7, 255]);
    let stored = block.len();
    block.extend([0xcd; 13]);
    assert_eq!(parsed(&block), [5, 6, 7, 255]);
    assert_eq!(Dib::parse(&block, MAX).unwrap().stored_len(), stored);
    // The part that is the bitmap reads the same without the rest.
    assert_eq!(parsed(&block[..stored]), [5, 6, 7, 255]);
}

#[test]
fn a_picture_with_too_many_pixels_is_too_large() {
    let block = plain_header(1_001, 1_000, 32, COMPRESSION_NONE);
    assert_eq!(Dib::parse(&block, MAX).err(), Some(ReadError::TooLarge));
    let endless = plain_header(i32::MAX, i32::MIN, 32, COMPRESSION_NONE);
    assert_eq!(Dib::parse(&endless, MAX).err(), Some(ReadError::TooLarge));
}

#[test]
fn what_is_no_true_colour_bitmap_is_unreadable() {
    let pixel = [1_u8, 2, 3, 4];
    let with_pixel = |mut header: Vec<u8>| {
        header.extend(pixel);
        header
    };
    let mut wrong_header_len = with_pixel(plain_header(1, 1, 32, COMPRESSION_NONE));
    wrong_header_len[..4].copy_from_slice(&41_u32.to_le_bytes());
    let mut huge_palette = with_pixel(plain_header(1, 1, 32, COMPRESSION_NONE));
    huge_palette[PALETTE_COUNT_AT..PALETTE_COUNT_AT + 4].copy_from_slice(&257_u32.to_le_bytes());
    let blocks = [
        Vec::new(),
        vec![40, 0, 0],
        plain_header(1, 1, 32, COMPRESSION_NONE)[..39].to_vec(),
        wrong_header_len,
        huge_palette,
        with_pixel(plain_header(0, 1, 32, COMPRESSION_NONE)),
        with_pixel(plain_header(-1, 1, 32, COMPRESSION_NONE)),
        with_pixel(plain_header(1, 0, 32, COMPRESSION_NONE)),
        // A palette picture, 16 bits, and two packed forms.
        with_pixel(plain_header(1, 1, 8, COMPRESSION_NONE)),
        with_pixel(plain_header(1, 1, 16, COMPRESSION_NONE)),
        with_pixel(plain_header(1, 1, 32, 1)),
        with_pixel(plain_header(1, 1, 24, COMPRESSION_MASKS)),
        // The rows end before the picture does.
        plain_header(1, 1, 32, COMPRESSION_NONE),
        with_pixel(plain_header(1, 2, 32, COMPRESSION_NONE)),
        with_pixel(plain_header(2, 1, 32, COMPRESSION_NONE)),
    ];
    for (at, block) in blocks.iter().enumerate() {
        let outcome = Dib::parse(block, MAX).err();
        assert_eq!(outcome, Some(ReadError::Unreadable), "block {at}");
    }
}

#[test]
fn masks_that_are_not_one_byte_for_each_colour_are_unreadable() {
    let mask_sets = [
        // Five, six and five bits.
        [0xf800_u32, 0x07e0, 0x001f, 0],
        // Two colours in one byte.
        [0x00ff_0000, 0x00ff_0000, 0x0000_00ff, 0],
        // A colour missing.
        [0x00ff_0000, 0, 0x0000_00ff, 0],
        // A byte that starts between two bytes.
        [0x0ff0_0000, 0x0000_ff00, 0x0000_00ff, 0],
        // Alpha in the byte of a colour.
        [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0x0000_00ff],
        // Alpha of four bits.
        [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xf000_0000],
    ];
    for masks in mask_sets {
        let mut block = masked_header(HEADER_V5_LEN, 1, 1, masks);
        block.extend([1, 2, 3, 4]);
        let outcome = Dib::parse(&block, MAX).err();
        assert_eq!(outcome, Some(ReadError::Unreadable), "{masks:x?}");
    }
}

#[test]
fn a_row_that_does_not_exist_is_left_untouched() {
    let mut block = plain_header(1, 1, 32, COMPRESSION_NONE);
    block.extend([5, 6, 7, 255]);
    let dib = Dib::parse(&block, MAX).unwrap();
    let mut out = [0xee_u8; 4];
    dib.row(1, &mut out);
    assert_eq!(out, [0xee; 4]);
    // A buffer that is too short takes the pixels that fit.
    let mut short = [0xee_u8; 3];
    dib.row(0, &mut short);
    assert_eq!(short, [0xee; 3]);
}

#[test]
fn a_written_bitmap_reads_back_as_the_same_picture() {
    let (width, height) = (5_u32, 4_u32);
    let pixels: Vec<u8> = (0..width * height * 4)
        .map(|at| (at * 7 + 3) as u8)
        .collect();
    let mut bitmap = vec![0_u8; byte_len(width, height).unwrap()];
    bitmap[..HEADER_LEN].copy_from_slice(&header(width, height).unwrap());
    // In strips of one, two and one rows, as a decoder hands them over.
    let row_len = (width * 4) as usize;
    place_rows(&mut bitmap, width, height, 0, &pixels[..row_len]);
    place_rows(&mut bitmap, width, height, 1, &pixels[row_len..row_len * 3]);
    place_rows(&mut bitmap, width, height, 3, &pixels[row_len * 3..]);

    let dib = Dib::parse(&bitmap, MAX).unwrap();
    assert_eq!((dib.width(), dib.height()), (width, height));
    assert_eq!(dib.stored_len(), bitmap.len());
    assert_eq!(read(&dib), pixels);
    // The bottom row of the picture is the first row of the bitmap.
    assert_eq!(
        bitmap[HEADER_LEN..HEADER_LEN + row_len],
        pixels[row_len * 3..]
    );
}

#[test]
fn rows_beyond_the_picture_are_not_placed() {
    let mut bitmap = vec![0_u8; byte_len(1, 2).unwrap()];
    let before = bitmap.clone();
    place_rows(&mut bitmap, 1, 2, 2, &[9, 9, 9, 9]);
    place_rows(&mut bitmap, 0, 2, 0, &[9, 9, 9, 9]);
    assert_eq!(bitmap, before);
    // A strip that runs past the last row stops there.
    place_rows(&mut bitmap, 1, 2, 1, &[1, 1, 1, 1, 2, 2, 2, 2]);
    assert_eq!(bitmap[HEADER_LEN..], [1, 1, 1, 1, 0, 0, 0, 0]);
}

#[test]
fn the_header_states_the_layout_the_app_writes() {
    let header = header(640, 480).unwrap();
    assert_eq!(u32_at(&header, 0), Some(40));
    assert_eq!(i32_at(&header, WIDTH_AT), Some(640));
    assert_eq!(i32_at(&header, HEIGHT_AT), Some(480));
    assert_eq!(u16_at(&header, PLANES_AT), Some(1));
    assert_eq!(u16_at(&header, BITS_AT), Some(32));
    assert_eq!(u32_at(&header, COMPRESSION_AT), Some(COMPRESSION_NONE));
    assert_eq!(u32_at(&header, IMAGE_SIZE_AT), Some(640 * 480 * 4));
    assert_eq!(byte_len(640, 480), Some(40 + 640 * 480 * 4));
}

#[test]
fn a_picture_too_large_for_the_format_has_no_header() {
    assert_eq!(byte_len(u32::MAX, 1), None);
    assert_eq!(byte_len(40_000, 40_000), None);
    assert_eq!(header(40_000, 40_000), None);
    assert_eq!(byte_len(0, 0), Some(HEADER_LEN));
}
