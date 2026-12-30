//! The byte layouts of the clipboard formats the history reads and writes.
//!
//! The clipboard hands over blocks of memory that another program filled,
//! often a little longer than what was put in them. Everything here takes
//! such a block as plain bytes and trusts none of it: no length, offset or
//! count is believed before it is checked against the block.

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

use super::dib::Dib;
use super::item::{RichFormat, RichText};
use super::port::{PictureForm, ReadError, ReadLimits, Undeveloped};

/// Bytes of the header before a list of dropped files: an offset, a
/// point and two flags.
const DROP_HEADER_LEN: usize = 20;
/// Where the header says whether the names are UTF-16.
const DROP_WIDE_AT: usize = 16;

/// How a PNG file starts.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
/// Bytes of a PNG chunk besides its data: length, type and checksum.
const PNG_CHUNK_FRAME: usize = 12;
/// Bytes of data in the first chunk of a PNG file, which starts with the
/// width and the height.
const PNG_HEADER_LEN: usize = 13;

fn u32_le(bytes: &[u8], at: usize) -> Option<u32> {
    let field = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(*field.first_chunk()?))
}

fn u32_be(bytes: &[u8], at: usize) -> Option<u32> {
    let field = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(*field.first_chunk()?))
}

fn utf16_units(bytes: &[u8]) -> impl Iterator<Item = u16> + '_ {
    bytes.chunks_exact(2).map(|pair| match *pair {
        [low, high] => u16::from_le_bytes([low, high]),
        _ => 0,
    })
}

/// The text of the clipboard's Unicode format: UTF-16 up to the first
/// zero, or to the end of the block when the zero is missing. A text of
/// more than `max_bytes` bytes is not read.
pub fn text_from_utf16(bytes: &[u8], max_bytes: usize) -> Result<String, ReadError> {
    let units = || utf16_units(bytes).take_while(|unit| *unit != 0);
    // Every unit becomes at least one byte of text, so this refuses a
    // text that is far too long before any of it is copied.
    if units().nth(max_bytes).is_some() {
        return Err(ReadError::TooLarge);
    }
    let text: String = char::decode_utf16(units())
        .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    if text.len() > max_bytes {
        return Err(ReadError::TooLarge);
    }
    Ok(text)
}

/// A text as the clipboard's Unicode format wants it: UTF-16 with a zero
/// at the end.
pub fn text_to_utf16(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// How many files a list of dropped files may name, and how many bytes
/// their paths may take together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropLimits {
    pub max_files: usize,
    pub max_bytes: usize,
}

/// The paths in a list of dropped files, the form in which Explorer
/// copies files.
pub fn drop_list(bytes: &[u8], limits: DropLimits) -> Result<Vec<PathBuf>, ReadError> {
    let start = u32_le(bytes, 0).ok_or(ReadError::Unreadable)? as usize;
    let wide = u32_le(bytes, DROP_WIDE_AT).ok_or(ReadError::Unreadable)? != 0;
    // Names in the code page of the program that wrote them are a form
    // from before Unicode that current programs no longer write.
    if !wide || start < DROP_HEADER_LEN {
        return Err(ReadError::Unreadable);
    }
    let names = bytes.get(start..).ok_or(ReadError::Unreadable)?;
    let mut paths = Vec::new();
    let mut name: Vec<u16> = Vec::new();
    let mut room = limits.max_bytes;
    for unit in utf16_units(names) {
        if unit != 0 {
            // Every unit becomes at least one byte of a path, so a name
            // that is far too long is refused before it is copied.
            if name.len() == room {
                return Err(ReadError::TooLarge);
            }
            name.push(unit);
            continue;
        }
        // Each name ends with a zero, and an empty name ends the list.
        if name.is_empty() {
            return Ok(paths);
        }
        if paths.len() == limits.max_files {
            return Err(ReadError::TooLarge);
        }
        let path = PathBuf::from(OsString::from_wide(&name));
        room = room
            .checked_sub(path.as_os_str().len())
            .ok_or(ReadError::TooLarge)?;
        paths.push(path);
        name.clear();
    }
    // The block ended in the middle of a name, or before the empty name
    // that ends the list.
    Err(ReadError::Unreadable)
}

/// Paths as a list of dropped files. `None` when the list would not fit
/// the format.
pub fn drop_list_bytes(paths: &[PathBuf]) -> Option<Vec<u8>> {
    let mut bytes = vec![0_u8; DROP_HEADER_LEN];
    let start = u32::try_from(DROP_HEADER_LEN).ok()?;
    bytes.get_mut(..4)?.copy_from_slice(&start.to_le_bytes());
    bytes
        .get_mut(DROP_WIDE_AT..DROP_WIDE_AT + 4)?
        .copy_from_slice(&1_u32.to_le_bytes());
    for path in paths {
        let name: Vec<u16> = path.as_os_str().encode_wide().collect();
        // A zero inside a name would end it early, and an empty name
        // would end the list.
        if name.is_empty() || name.contains(&0) {
            return None;
        }
        bytes.extend(name.into_iter().chain([0]).flat_map(u16::to_le_bytes));
    }
    bytes.extend([0, 0]);
    Some(bytes)
}

/// Copies the formatted text out of a block. `None` when there is none in
/// it, or more than `max_bytes`: formatting is an extra, and a copy is
/// kept without it rather than not at all.
pub fn rich(format: RichFormat, block: &[u8], max_bytes: usize) -> Option<RichText> {
    let data = trim_rich(format, block);
    (!data.is_empty() && data.len() <= max_bytes).then(|| RichText {
        format,
        data: data.to_vec(),
    })
}

/// Formatted text as it goes back on the clipboard: with a zero at the
/// end, which is how many programs find where it stops.
pub fn rich_with_end(data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(data.len() + 1);
    bytes.extend_from_slice(data);
    bytes.push(0);
    bytes
}

/// The part of a block that is the formatted text itself, without what
/// the block holds beyond it.
pub fn trim_rich(format: RichFormat, bytes: &[u8]) -> &[u8] {
    let stated = match format {
        RichFormat::Html => html_end(bytes),
        RichFormat::Rtf => None,
    };
    // Both formats are text without a zero in it, so the first zero is
    // where the text ends when nothing better is known.
    let end = stated
        .or_else(|| bytes.iter().position(|byte| *byte == 0))
        .unwrap_or(bytes.len());
    bytes.get(..end).unwrap_or(bytes)
}

/// Where the clipboard's HTML format says that it ends: the number after
/// `EndHTML:` in its first lines.
fn html_end(bytes: &[u8]) -> Option<usize> {
    const KEY: &[u8] = b"EndHTML:";
    /// The description comes first and is a few short lines.
    const DESCRIPTION_MAX: usize = 512;
    let head = bytes.get(..DESCRIPTION_MAX).unwrap_or(bytes);
    let at = head.windows(KEY.len()).position(|window| window == KEY)?;
    let digits = head.get(at + KEY.len()..)?;
    let count = digits
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let end: usize = std::str::from_utf8(digits.get(..count)?)
        .ok()?
        .parse()
        .ok()?;
    (end > 0 && end <= bytes.len()).then_some(end)
}

/// The size a PNG file says it has, and how many bytes of the block are
/// that file. `None` when the block does not hold a complete PNG file.
///
/// Only the structure is looked at. Whether the picture can be shown is
/// for the decoder to say; this lets a size that is too large be refused
/// before any decoder sees it.
pub fn png_extent(bytes: &[u8]) -> Option<PngExtent> {
    if bytes.get(..PNG_SIGNATURE.len())? != PNG_SIGNATURE {
        return None;
    }
    let mut at = PNG_SIGNATURE.len();
    let mut size = None;
    loop {
        let data_len = usize::try_from(u32_be(bytes, at)?).ok()?;
        let kind = bytes.get(at + 4..at + 8)?;
        let end = at.checked_add(PNG_CHUNK_FRAME)?.checked_add(data_len)?;
        if end > bytes.len() {
            return None;
        }
        match (kind, size) {
            // The header comes first and says the size.
            (b"IHDR", None) if data_len == PNG_HEADER_LEN => {
                size = Some((u32_be(bytes, at + 8)?, u32_be(bytes, at + 12)?));
            }
            (_, None) => return None,
            (b"IEND", Some((width, height))) => {
                return Some(PngExtent {
                    width,
                    height,
                    len: end,
                });
            }
            _ => {}
        }
        at = end;
    }
}

/// What the structure of a PNG file says about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PngExtent {
    pub width: u32,
    pub height: u32,
    /// Bytes from the start of the file to the end of its last chunk.
    pub len: usize,
}

fn fits(width: u32, height: u32, max_pixels: usize) -> bool {
    let pixels = u64::from(width) * u64::from(height);
    usize::try_from(pixels).is_ok_and(|pixels| pixels <= max_pixels)
}

/// Copies a PNG file out of a block, when its structure is whole and its
/// size is one the app keeps. Whether it can be shown is found out later,
/// when the clipboard is no longer held open.
pub fn picture_png(block: &[u8], limits: &ReadLimits) -> Result<Undeveloped, ReadError> {
    let extent = png_extent(block).ok_or(ReadError::Unreadable)?;
    if extent.width == 0 || extent.height == 0 {
        return Err(ReadError::Unreadable);
    }
    if extent.len > limits.max_bytes || !fits(extent.width, extent.height, limits.max_pixels) {
        return Err(ReadError::TooLarge);
    }
    let file = block.get(..extent.len).ok_or(ReadError::Unreadable)?;
    Ok(Undeveloped {
        form: PictureForm::Png,
        bytes: file.to_vec(),
    })
}

/// Copies a bitmap out of a block, when its header is one the app reads
/// and its size is one the app keeps.
pub fn picture_bitmap(block: &[u8], limits: &ReadLimits) -> Result<Undeveloped, ReadError> {
    let stored = Dib::parse(block, limits.max_pixels)?.stored_len();
    let bitmap = block.get(..stored).ok_or(ReadError::Unreadable)?;
    Ok(Undeveloped {
        form: PictureForm::Dib,
        bytes: bitmap.to_vec(),
    })
}

#[cfg(test)]
mod tests;
