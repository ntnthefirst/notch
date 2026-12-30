use super::*;
use crate::clipboard::{dib, wire};

/// A picture with something else in every pixel, also in the alpha.
fn pixels(width: u32, height: u32) -> Vec<u8> {
    (0..width * height)
        .flat_map(|at| {
            let (x, y) = (at % width, at / width);
            [
                (x * 5) as u8,
                (y * 9) as u8,
                (at * 3) as u8,
                (255 - at % 200) as u8,
            ]
        })
        .collect()
}

fn pack(codec: &Codec, width: u32, height: u32, bgra: &[u8], strip_rows: usize) -> Vec<u8> {
    let mut writer = codec.writer(width, height).unwrap();
    for strip in bgra.chunks(width as usize * BYTES_PER_PIXEL * strip_rows) {
        writer.rows(strip).unwrap();
    }
    writer.finish().unwrap()
}

fn unpack(reader: &Reader<'_>, strip_rows: u32) -> Vec<u8> {
    let row_len = reader.width() as usize * BYTES_PER_PIXEL;
    let mut all = vec![0_u8; row_len * reader.height() as usize];
    let strips = all.chunks_mut(row_len * strip_rows as usize);
    for (at, strip) in strips.enumerate() {
        reader.rows(at as u32 * strip_rows, strip).unwrap();
    }
    all
}

#[test]
fn a_picture_comes_back_from_its_file_unchanged() {
    let codec = Codec::new().unwrap();
    let (width, height) = (37, 23);
    let original = pixels(width, height);
    let file = pack(&codec, width, height, &original, 5);

    let extent = wire::png_extent(&file).unwrap();
    assert_eq!((extent.width, extent.height), (width, height));
    assert_eq!(extent.len, file.len());

    let reader = codec.open(&file).unwrap();
    assert_eq!((reader.width(), reader.height()), (width, height));
    // Read in other strips than it was written in.
    assert_eq!(unpack(&reader, 7), original);
    assert_eq!(unpack(&reader, 23), original);
}

#[test]
fn a_file_is_much_smaller_than_the_pixels_of_a_plain_picture() {
    let codec = Codec::new().unwrap();
    let (width, height) = (640, 360);
    // Two flat areas, as on a screenshot of a window.
    let row: Vec<u8> = (0..width)
        .flat_map(|x| {
            if x < 200 {
                [240, 240, 240, 255]
            } else {
                [32, 32, 32, 255]
            }
        })
        .collect();
    let bgra = row.repeat(height as usize);
    let file = pack(&codec, width, height, &bgra, 64);
    assert!(file.len() * 50 < bgra.len(), "{} bytes", file.len());
    assert_eq!(unpack(&codec.open(&file).unwrap(), 64), bgra);
}

#[test]
fn what_is_no_png_file_is_refused() {
    let codec = Codec::new().unwrap();
    assert!(codec.open(&[]).is_err());
    assert!(
        codec
            .open(b"this is a text and not a picture at all")
            .is_err()
    );
    let file = pack(&codec, 4, 4, &pixels(4, 4), 4);
    assert!(
        codec.open(&file[..file.len() / 2]).is_err() || {
            // A decoder may open half a file and fail when the rows are asked.
            let reader = codec.open(&file[..file.len() / 2]).unwrap();
            reader.rows(0, &mut [0_u8; 64]).is_err()
        }
    );
}

#[test]
fn another_kind_of_picture_is_refused() {
    let codec = Codec::new().unwrap();
    // A bitmap file: a file header of fourteen bytes, then the bitmap.
    let (width, height) = (2_u32, 2_u32);
    let bitmap_len = dib::byte_len(width, height).unwrap();
    let mut file = b"BM".to_vec();
    file.extend(((14 + bitmap_len) as u32).to_le_bytes());
    file.extend([0; 4]);
    file.extend(((14 + dib::HEADER_LEN) as u32).to_le_bytes());
    file.extend(dib::header(width, height).unwrap());
    file.extend([0x80; 16]);
    let outcome = codec.open(&file).err().map(|error| error.code());
    assert_eq!(outcome, Some(WINCODEC_ERR_UNKNOWNIMAGEFORMAT));
}

#[test]
fn a_file_with_rows_missing_is_not_finished() {
    let codec = Codec::new().unwrap();
    let mut writer = codec.writer(4, 4).unwrap();
    writer.rows(&pixels(4, 2)).unwrap();
    assert!(writer.finish().is_err());
}

#[test]
fn more_rows_than_the_picture_has_are_refused() {
    let codec = Codec::new().unwrap();
    let mut writer = codec.writer(4, 2).unwrap();
    assert!(writer.rows(&pixels(4, 3)).is_err());

    let file = pack(&codec, 4, 2, &pixels(4, 2), 2);
    let reader = codec.open(&file).unwrap();
    assert!(reader.rows(1, &mut [0_u8; 32]).is_err());
    assert!(reader.rows(0, &mut [0_u8; 3]).is_err());
}

#[test]
fn a_picture_without_a_size_cannot_be_written() {
    let codec = Codec::new().unwrap();
    assert!(codec.writer(0, 4).is_err());
    assert!(codec.writer(4, 0).is_err());
    assert!(codec.writer(u32::MAX, 1).is_err());
}

#[test]
fn two_codecs_on_one_thread_do_not_disturb_each_other() {
    let first = Codec::new().unwrap();
    let file = {
        let second = Codec::new().unwrap();
        pack(&second, 3, 3, &pixels(3, 3), 1)
    };
    assert_eq!(unpack(&first.open(&file).unwrap(), 1), pixels(3, 3));
}
