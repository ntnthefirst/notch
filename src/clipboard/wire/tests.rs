use super::*;
use crate::clipboard::dib;
use crate::clipboard::port::PictureForm;

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

const ROOMY: usize = 10_000;

/// Room for `max_files` files and plenty of bytes.
fn up_to(max_files: usize) -> DropLimits {
    DropLimits {
        max_files,
        max_bytes: ROOMY,
    }
}

/// A PNG chunk. The checksum is left empty: only a decoder reads it.
fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut bytes = (data.len() as u32).to_be_bytes().to_vec();
    bytes.extend(kind);
    bytes.extend(data);
    bytes.extend([0; 4]);
    bytes
}

fn png(width: u32, height: u32, data: &[u8]) -> Vec<u8> {
    let mut header = width.to_be_bytes().to_vec();
    header.extend(height.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    let mut bytes = PNG_SIGNATURE.to_vec();
    bytes.extend(chunk(b"IHDR", &header));
    bytes.extend(chunk(b"IDAT", data));
    bytes.extend(chunk(b"IEND", &[]));
    bytes
}

#[test]
fn text_goes_to_utf16_and_back_unchanged() {
    for text in [
        "",
        "hallo",
        "  twee regels\r\n\tmet tabs  ",
        "caf\u{e9} \u{20ac} \u{1f600} e\u{301}",
    ] {
        let bytes = text_to_utf16(text);
        assert_eq!(bytes.len(), (text.encode_utf16().count() + 1) * 2);
        assert_eq!(bytes[bytes.len() - 2..], [0, 0]);
        assert_eq!(text_from_utf16(&bytes, ROOMY).as_deref(), Ok(text));
    }
}

#[test]
fn text_ends_at_the_first_zero_or_at_the_end_of_the_block() {
    let read = |bytes: &[u8]| text_from_utf16(bytes, ROOMY);
    let mut bytes = utf16("abc");
    assert_eq!(read(&bytes).as_deref(), Ok("abc"));
    bytes.extend([0, 0]);
    bytes.extend(utf16("rommel na het einde"));
    assert_eq!(read(&bytes).as_deref(), Ok("abc"));
    // A block of an odd length: the half unit at the end is not text.
    assert_eq!(read(&[b'a', 0, b'b']).as_deref(), Ok("a"));
    assert_eq!(read(&[]).as_deref(), Ok(""));
}

#[test]
fn half_a_surrogate_pair_becomes_a_replacement_mark() {
    let bytes: Vec<u8> = [0x0061_u16, 0xd83d, 0x0062]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(text_from_utf16(&bytes, ROOMY).as_deref(), Ok("a\u{fffd}b"));
}

#[test]
fn a_text_longer_than_allowed_is_not_read() {
    let exact = utf16("12345");
    assert_eq!(text_from_utf16(&exact, 5).as_deref(), Ok("12345"));
    assert_eq!(text_from_utf16(&exact, 4), Err(ReadError::TooLarge));
    // Three characters, but nine bytes once kept.
    let wide = utf16("\u{20ac}\u{20ac}\u{20ac}");
    assert_eq!(text_from_utf16(&wide, 8), Err(ReadError::TooLarge));
    assert!(text_from_utf16(&wide, 9).is_ok());
    // What comes after the end of the text does not count.
    let mut padded = utf16("ab");
    padded.extend([0; 400]);
    assert_eq!(text_from_utf16(&padded, 2).as_deref(), Ok("ab"));
}

#[test]
fn a_drop_list_goes_to_bytes_and_back_unchanged() {
    let files = paths(&[
        r"C:\Users\jan\verslag.pdf",
        "D:\\foto's\\zomer \u{2600}.png",
        r"\\server\share\map",
    ]);
    let bytes = drop_list_bytes(&files).unwrap();
    assert_eq!(drop_list(&bytes, up_to(10)), Ok(files));
}

#[test]
fn a_drop_list_may_be_longer_than_its_names() {
    let files = paths(&[r"C:\a.txt"]);
    let mut bytes = drop_list_bytes(&files).unwrap();
    bytes.extend([0xcd; 9]);
    assert_eq!(drop_list(&bytes, up_to(10)), Ok(files));
}

#[test]
fn the_names_start_where_the_header_says() {
    let files = paths(&[r"C:\a.txt", r"C:\b.txt"]);
    let plain = drop_list_bytes(&files).unwrap();
    // The same list with eight unused bytes between header and names.
    let mut moved = plain[..DROP_HEADER_LEN].to_vec();
    moved[..4].copy_from_slice(&28_u32.to_le_bytes());
    moved.extend([0xee; 8]);
    moved.extend(&plain[DROP_HEADER_LEN..]);
    assert_eq!(drop_list(&moved, up_to(10)), Ok(files));
}

#[test]
fn an_empty_drop_list_names_no_files() {
    let bytes = drop_list_bytes(&[]).unwrap();
    assert_eq!(drop_list(&bytes, up_to(10)), Ok(Vec::new()));
}

#[test]
fn more_files_than_allowed_are_too_many() {
    let files = paths(&[r"C:\1", r"C:\2", r"C:\3"]);
    let bytes = drop_list_bytes(&files).unwrap();
    assert_eq!(drop_list(&bytes, up_to(2)), Err(ReadError::TooLarge));
    assert_eq!(drop_list(&bytes, up_to(3)), Ok(files));
}

#[test]
fn paths_that_take_more_bytes_than_allowed_are_too_large() {
    let files = paths(&[r"C:\een", r"C:\twee"]);
    let bytes = drop_list_bytes(&files).unwrap();
    let limits = |max_bytes| DropLimits {
        max_files: 10,
        max_bytes,
    };
    assert_eq!(drop_list(&bytes, limits(13)), Ok(files));
    assert_eq!(drop_list(&bytes, limits(12)), Err(ReadError::TooLarge));
    assert_eq!(drop_list(&bytes, limits(0)), Err(ReadError::TooLarge));
    // One endless name is refused as soon as it is too long.
    let mut endless = bytes[..DROP_HEADER_LEN].to_vec();
    endless.extend(utf16(&"x".repeat(5_000)));
    assert_eq!(drop_list(&endless, limits(100)), Err(ReadError::TooLarge));
}

#[test]
fn a_damaged_drop_list_is_unreadable() {
    let good = drop_list_bytes(&paths(&[r"C:\a.txt"])).unwrap();
    let unreadable = Err(ReadError::Unreadable);

    assert_eq!(drop_list(&[], up_to(10)), unreadable);
    assert_eq!(
        drop_list(&good[..DROP_HEADER_LEN - 1], up_to(10)),
        unreadable
    );

    // Cut in the middle of the name.
    assert_eq!(drop_list(&good[..good.len() - 6], up_to(10)), unreadable);

    let mut beyond = good.clone();
    beyond[..4].copy_from_slice(&9_999_u32.to_le_bytes());
    assert_eq!(drop_list(&beyond, up_to(10)), unreadable);

    let mut inside_header = good.clone();
    inside_header[..4].copy_from_slice(&4_u32.to_le_bytes());
    assert_eq!(drop_list(&inside_header, up_to(10)), unreadable);

    let mut not_wide = good;
    not_wide[DROP_WIDE_AT..DROP_WIDE_AT + 4].copy_from_slice(&0_u32.to_le_bytes());
    assert_eq!(drop_list(&not_wide, up_to(10)), unreadable);
}

#[test]
fn a_name_that_would_break_the_list_is_not_written() {
    assert_eq!(drop_list_bytes(&paths(&[r"C:\a", ""])), None);
    assert_eq!(drop_list_bytes(&paths(&["C:\\a\0b"])), None);
}

#[test]
fn html_ends_where_its_description_says() {
    let body = "<b>vet</b>";
    // Both numbers are ten digits wide, so the description is 55 bytes.
    let end = 55 + body.len();
    let html = format!(
        "Version:0.9\r\nStartHTML:{:010}\r\nEndHTML:{end:010}\r\n{body}",
        55
    );
    assert_eq!(html.len(), end);
    let mut block = html.clone().into_bytes();
    block.extend(b"rommel na het einde");
    assert_eq!(trim_rich(RichFormat::Html, &block), html.as_bytes());
}

#[test]
fn html_without_a_usable_end_stops_at_the_first_zero() {
    for description in [
        &b"<b>geen beschrijving</b>"[..],
        b"EndHTML:\r\n<b>x</b>",
        b"EndHTML:0\r\n<b>x</b>",
        b"EndHTML:99999\r\n<b>x</b>",
        b"EndHTML:99999999999999999999999999\r\n<b>x</b>",
    ] {
        let mut block = description.to_vec();
        block.extend([0, b'r', b'o', b'm']);
        assert_eq!(trim_rich(RichFormat::Html, &block), description);
        assert_eq!(trim_rich(RichFormat::Html, description), description);
    }
}

#[test]
fn rich_text_stops_at_the_first_zero() {
    let rtf = b"{\\rtf1 EndHTML:3 \\b vet}";
    let mut block = rtf.to_vec();
    assert_eq!(trim_rich(RichFormat::Rtf, &block), rtf);
    block.extend([0, 0, 0xcd, 0xcd]);
    assert_eq!(trim_rich(RichFormat::Rtf, &block), rtf);
    assert_eq!(trim_rich(RichFormat::Rtf, &[]), b"");
}

#[test]
fn formatted_text_goes_back_with_a_zero_at_the_end() {
    assert_eq!(rich_with_end(b"{\\rtf1}"), b"{\\rtf1}\0");
    assert_eq!(rich_with_end(b""), b"\0");
    let block = rich_with_end(b"{\\rtf1 x}");
    assert_eq!(trim_rich(RichFormat::Rtf, &block), b"{\\rtf1 x}");
}

#[test]
fn a_png_file_tells_its_size_and_its_length() {
    let file = png(640, 480, &[1, 2, 3, 4, 5]);
    let extent = PngExtent {
        width: 640,
        height: 480,
        len: file.len(),
    };
    assert_eq!(png_extent(&file), Some(extent));
    // What the block holds after the file does not belong to it.
    let mut block = file;
    block.extend([0xcd; 7]);
    assert_eq!(png_extent(&block), Some(extent));
}

#[test]
fn a_block_that_is_no_complete_png_file_tells_nothing() {
    let file = png(2, 2, &[9; 40]);
    assert_eq!(png_extent(&[]), None);
    assert_eq!(png_extent(&PNG_SIGNATURE), None);
    assert_eq!(png_extent(b"GIF89a and so on, long enough"), None);
    for cut in [9, 20, 33, file.len() - 1] {
        assert_eq!(png_extent(&file[..cut]), None, "cut at {cut}");
    }

    // A chunk that says it is longer than the block.
    let mut lying = file.clone();
    lying[33..37].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(png_extent(&lying), None);

    // No header before the first data.
    let mut headless = PNG_SIGNATURE.to_vec();
    headless.extend(chunk(b"IDAT", &[1, 2]));
    headless.extend(chunk(b"IEND", &[]));
    assert_eq!(png_extent(&headless), None);

    // A header of the wrong length.
    let mut short = PNG_SIGNATURE.to_vec();
    short.extend(chunk(b"IHDR", &[0, 0, 0, 2]));
    short.extend(chunk(b"IEND", &[]));
    assert_eq!(png_extent(&short), None);
}

const LIMITS: ReadLimits = ReadLimits {
    max_bytes: 200,
    max_pixels: 10_000,
    max_files: 10,
};

#[test]
fn formatted_text_is_copied_out_without_what_follows_it() {
    let mut block = b"{\\rtf1 vet}".to_vec();
    block.extend([0, 0xcd, 0xcd]);
    let kept = rich(RichFormat::Rtf, &block, 200).unwrap();
    assert_eq!(kept.format, RichFormat::Rtf);
    assert_eq!(kept.data, b"{\\rtf1 vet}");
}

#[test]
fn formatted_text_that_is_empty_or_too_large_is_left_out() {
    assert!(rich(RichFormat::Html, &[], 200).is_none());
    assert!(rich(RichFormat::Html, &[0, b'x'], 200).is_none());
    let long = [b'x'; 201];
    assert!(rich(RichFormat::Html, &long, 200).is_none());
    assert!(rich(RichFormat::Html, &long[..200], 200).is_some());
}

#[test]
fn a_png_file_is_copied_out_without_what_follows_it() {
    let file = png(100, 100, &[7; 30]);
    let mut block = file.clone();
    block.extend([0xcd; 11]);
    let raw = picture_png(&block, &LIMITS).unwrap();
    assert_eq!(raw.form, PictureForm::Png);
    assert_eq!(raw.bytes, file);
}

#[test]
fn a_png_file_that_is_too_large_is_not_copied_out() {
    let too_large = Err(ReadError::TooLarge);
    // By its pixels, whatever the file weighs.
    assert_eq!(picture_png(&png(101, 100, &[7; 30]), &LIMITS), too_large);
    assert_eq!(
        picture_png(&png(u32::MAX, u32::MAX, &[]), &LIMITS),
        too_large
    );
    // By its bytes.
    let heavy = png(10, 10, &[7; 200]);
    assert_eq!(picture_png(&heavy, &LIMITS), too_large);
    let unreadable = Err(ReadError::Unreadable);
    assert_eq!(picture_png(b"no picture", &LIMITS), unreadable);
    assert_eq!(picture_png(&png(0, 10, &[7; 30]), &LIMITS), unreadable);
}

#[test]
fn a_bitmap_is_copied_out_without_what_follows_it() {
    let mut bitmap = dib::header(3, 2).unwrap().to_vec();
    bitmap.extend([9; 24]);
    let mut block = bitmap.clone();
    block.extend([0xcd; 5]);
    let raw = picture_bitmap(&block, &LIMITS).unwrap();
    assert_eq!(raw.form, PictureForm::Dib);
    assert_eq!(raw.bytes, bitmap);
}

#[test]
fn a_bitmap_that_is_too_large_or_damaged_is_not_copied_out() {
    let large = dib::header(101, 100).unwrap();
    assert_eq!(picture_bitmap(&large, &LIMITS), Err(ReadError::TooLarge));
    let cut = dib::header(3, 2).unwrap();
    assert_eq!(picture_bitmap(&cut, &LIMITS), Err(ReadError::Unreadable));
    assert_eq!(picture_bitmap(&[], &LIMITS), Err(ReadError::Unreadable));
}
