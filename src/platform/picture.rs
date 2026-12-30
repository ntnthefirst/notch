//! Copied pictures, between the forms the clipboard holds and the form
//! the history keeps.
//!
//! The history keeps every picture as a PNG file: a screenshot is a few
//! megabytes that way and a few tens of megabytes as plain pixels. Going
//! there, the pixels pass by in strips and are fingerprinted on the way,
//! so the same picture is known again however it was packed.
//!
//! Everything here works on bytes in memory. Nothing goes near the
//! clipboard, and all of it may run on any thread.

use windows::Win32::Foundation::E_INVALIDARG;
use windows::core::{Error, Result as WinResult};

use super::hglobal::Block;
use super::png::{Codec, Reader};
use crate::clipboard::dib::{self, Dib};
use crate::clipboard::pixels::{BYTES_PER_PIXEL, Fingerprint};
use crate::clipboard::port::{Picture, PictureForm, ReadError, ReadLimits, Undeveloped};
use crate::clipboard::wire;
use crate::theme::clipboard::PICTURE_STRIP_ROWS;

fn failed(error: Error) -> ReadError {
    ReadError::Failed(error.code().0)
}

fn fits(width: u32, height: u32, limits: &ReadLimits) -> Result<(), ReadError> {
    let pixels = u64::from(width) * u64::from(height);
    if width == 0 || height == 0 {
        return Err(ReadError::Unreadable);
    }
    if !usize::try_from(pixels).is_ok_and(|pixels| pixels <= limits.max_pixels) {
        return Err(ReadError::TooLarge);
    }
    Ok(())
}

/// The strips a picture of `height` rows is handled in: the first row of
/// each and how many rows it has.
fn strips(height: u32) -> impl Iterator<Item = (u32, u32)> {
    (0..height)
        .step_by(PICTURE_STRIP_ROWS as usize)
        .map(move |first| (first, PICTURE_STRIP_ROWS.min(height - first)))
}

/// A buffer for the largest strip of a picture, and the bytes of one row.
fn strip_buffer(width: u32, height: u32) -> (Vec<u8>, usize) {
    let row_len = width as usize * BYTES_PER_PIXEL;
    let rows = PICTURE_STRIP_ROWS.min(height) as usize;
    (vec![0_u8; row_len * rows], row_len)
}

/// Turns a picture as the clipboard held it into one that can be kept.
pub fn develop(raw: Undeveloped, limits: &ReadLimits) -> Result<Picture, ReadError> {
    let codec = Codec::new().map_err(failed)?;
    match raw.form {
        PictureForm::Png => from_png(&codec, raw.bytes, limits),
        PictureForm::Dib => from_bitmap(&codec, &raw.bytes, limits),
    }
}

/// A PNG file is kept as it came. It is opened all the same: to know
/// that it can be shown, and for the fingerprint of its pixels.
fn from_png(codec: &Codec, png: Vec<u8>, limits: &ReadLimits) -> Result<Picture, ReadError> {
    if png.len() > limits.max_bytes {
        return Err(ReadError::TooLarge);
    }
    // The size the file states is checked before a decoder gets to
    // reserve memory for it.
    let stated = wire::png_extent(&png).ok_or(ReadError::Unreadable)?;
    fits(stated.width, stated.height, limits)?;
    let reader = codec.open(&png).map_err(|_| ReadError::Unreadable)?;
    let (width, height) = (reader.width(), reader.height());
    fits(width, height, limits)?;
    let mut fingerprint = Fingerprint::new(width, height);
    let (mut strip, row_len) = strip_buffer(width, height);
    for (first, rows) in strips(height) {
        let part = strip
            .get_mut(..rows as usize * row_len)
            .ok_or(ReadError::Unreadable)?;
        reader
            .rows(first, part)
            .map_err(|_| ReadError::Unreadable)?;
        fingerprint.rows(part);
    }
    drop(reader);
    Ok(Picture {
        width,
        height,
        png,
        fingerprint: fingerprint.finish(),
    })
}

fn from_bitmap(codec: &Codec, block: &[u8], limits: &ReadLimits) -> Result<Picture, ReadError> {
    let bitmap = Dib::parse(block, limits.max_pixels)?.without_unused_alpha();
    let (width, height) = (bitmap.width(), bitmap.height());
    fits(width, height, limits)?;
    let mut writer = codec.writer(width, height).map_err(failed)?;
    let mut fingerprint = Fingerprint::new(width, height);
    let (mut strip, row_len) = strip_buffer(width, height);
    for (first, rows) in strips(height) {
        let part = strip
            .get_mut(..rows as usize * row_len)
            .ok_or(ReadError::Unreadable)?;
        for (y, row) in (first..).zip(part.chunks_exact_mut(row_len)) {
            bitmap.row(y, row);
        }
        fingerprint.rows(part);
        writer.rows(part).map_err(failed)?;
    }
    let png = writer.finish().map_err(failed)?;
    if png.len() > limits.max_bytes {
        return Err(ReadError::TooLarge);
    }
    Ok(Picture {
        width,
        height,
        png,
        fingerprint: fingerprint.finish(),
    })
}

/// Unpacks an opened PNG file into `out` as a bitmap: the header, then
/// the rows. `out` must be as long as [`dib::byte_len`] says.
fn unpack(reader: &Reader<'_>, out: &mut [u8]) -> WinResult<()> {
    let invalid = || Error::from(E_INVALIDARG);
    let (width, height) = (reader.width(), reader.height());
    let header = dib::header(width, height).ok_or_else(invalid)?;
    out.get_mut(..dib::HEADER_LEN)
        .ok_or_else(invalid)?
        .copy_from_slice(&header);
    let (mut strip, row_len) = strip_buffer(width, height);
    for (first, rows) in strips(height) {
        let part = strip
            .get_mut(..rows as usize * row_len)
            .ok_or_else(invalid)?;
        reader.rows(first, part)?;
        dib::place_rows(out, width, height, first, part);
    }
    Ok(())
}

/// A kept picture as a bitmap in a block of global memory, for programs
/// that paste no PNG files. A picture of more than `max_pixels` pixels is
/// refused.
pub fn bitmap_block(png: &[u8], max_pixels: usize) -> WinResult<Block> {
    let invalid = || Error::from(E_INVALIDARG);
    let codec = Codec::new()?;
    let reader = codec.open(png)?;
    let (width, height) = (reader.width(), reader.height());
    let pixels = u64::from(width) * u64::from(height);
    if !usize::try_from(pixels).is_ok_and(|pixels| pixels <= max_pixels) {
        return Err(invalid());
    }
    let len = dib::byte_len(width, height).ok_or_else(invalid)?;
    let mut outcome = Ok(());
    let block = Block::filled(len, |bytes| outcome = unpack(&reader, bytes))?;
    outcome?;
    Ok(block)
}

#[cfg(test)]
mod tests;
