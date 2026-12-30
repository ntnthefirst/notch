//! Pictures as device-independent bitmaps: a header, then rows of pixels.
//!
//! This is the form in which the clipboard hands over a picture that did
//! not come as a PNG file, such as a screenshot made with Print Screen,
//! and the form many programs want when a picture is pasted.
//!
//! Reading trusts nothing in the header before it is checked against the
//! block. Only true-colour bitmaps are read, 24 or 32 bits a pixel: every
//! current program writes those. A bitmap with a palette is not a picture
//! the history keeps.

use super::pixels::BYTES_PER_PIXEL;
use super::port::ReadError;

/// Bytes of the plain header. The app writes this one.
pub const HEADER_LEN: usize = 40;
/// Bytes of the two newer headers, which hold the colour masks inside.
const HEADER_V4_LEN: usize = 108;
const HEADER_V5_LEN: usize = 124;

/// Pixels stored as they are, blue first.
const COMPRESSION_NONE: u32 = 0;
/// Pixels stored as they are, with masks that say where each colour is.
const COMPRESSION_MASKS: u32 = 3;
/// Bytes of the three colour masks that follow a plain header.
const MASKS_LEN: usize = 12;
/// Where the red, green, blue and alpha masks are, counted from the
/// start of the header. After a plain header the first three follow at
/// the same place.
const RED_MASK_AT: usize = 40;
const ALPHA_MASK_AT: usize = 52;
/// A bitmap of 24 or 32 bits can still carry a palette, as a hint for
/// screens that need one. It is skipped, and never longer than this.
const PALETTE_MAX: usize = 256;

const WIDTH_AT: usize = 4;
const HEIGHT_AT: usize = 8;
const PLANES_AT: usize = 12;
const BITS_AT: usize = 14;
const COMPRESSION_AT: usize = 16;
const IMAGE_SIZE_AT: usize = 20;
const PALETTE_COUNT_AT: usize = 32;

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(*bytes.get(at..)?.first_chunk()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?))
}

fn i32_at(bytes: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(*bytes.get(at..)?.first_chunk()?))
}

/// Where the colours of one pixel are, as byte positions in the pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Channels {
    blue: usize,
    green: usize,
    red: usize,
    /// `None` for a picture without transparency.
    alpha: Option<usize>,
}

/// A bitmap that was checked and can be read row by row.
#[derive(Debug)]
pub struct Dib<'a> {
    rows: &'a [u8],
    /// Where the rows start in the block.
    start: usize,
    width: u32,
    height: u32,
    top_down: bool,
    stride: usize,
    pixel_len: usize,
    channels: Channels,
}

impl<'a> Dib<'a> {
    /// Checks a block that should hold a bitmap. `max_pixels` is the
    /// largest picture that is read at all.
    pub fn parse(block: &'a [u8], max_pixels: usize) -> Result<Self, ReadError> {
        let damaged = ReadError::Unreadable;
        let header_len = u32_at(block, 0).ok_or(damaged)? as usize;
        if ![HEADER_LEN, HEADER_V4_LEN, HEADER_V5_LEN].contains(&header_len)
            || block.len() < header_len
        {
            return Err(damaged);
        }
        let width = i32_at(block, WIDTH_AT).ok_or(damaged)?;
        let height = i32_at(block, HEIGHT_AT).ok_or(damaged)?;
        // A negative height means the top row comes first.
        let (top_down, height) = (height < 0, height.unsigned_abs());
        let width = u32::try_from(width).map_err(|_| damaged)?;
        if width == 0 || height == 0 {
            return Err(damaged);
        }
        let pixels = u64::from(width) * u64::from(height);
        if !usize::try_from(pixels).is_ok_and(|pixels| pixels <= max_pixels) {
            return Err(ReadError::TooLarge);
        }
        let bits = u16_at(block, BITS_AT).ok_or(damaged)?;
        let compression = u32_at(block, COMPRESSION_AT).ok_or(damaged)?;
        let (pixel_len, masked) = match (bits, compression) {
            (24, COMPRESSION_NONE) => (3, false),
            (32, COMPRESSION_NONE) => (4, false),
            (32, COMPRESSION_MASKS) => (4, true),
            _ => return Err(damaged),
        };
        let palette = u32_at(block, PALETTE_COUNT_AT).ok_or(damaged)? as usize;
        if palette > PALETTE_MAX {
            return Err(damaged);
        }
        let masks_len = if masked && header_len == HEADER_LEN {
            MASKS_LEN
        } else {
            0
        };
        // Rows are padded to a multiple of four bytes.
        let stride = (width as usize * pixel_len).div_ceil(4) * 4;
        let start = header_len + masks_len + palette * 4;
        let rows = stride
            .checked_mul(height as usize)
            .and_then(|len| block.get(start..start.checked_add(len)?))
            .ok_or(damaged)?;
        Ok(Self {
            rows,
            start,
            width,
            height,
            top_down,
            stride,
            pixel_len,
            channels: channels(block, header_len, pixel_len, masked).ok_or(damaged)?,
        })
    }

    /// How many bytes of the block are the bitmap. A block can be longer.
    pub fn stored_len(&self) -> usize {
        self.start + self.rows.len()
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Writes row `y`, counted from the top, as blue, green, red and
    /// alpha for each pixel. `out` holds four bytes for every pixel of
    /// the row. A row that does not exist is left untouched.
    pub fn row(&self, y: u32, out: &mut [u8]) {
        let Some(row) = self.stored_row(y) else {
            return;
        };
        let Channels {
            blue,
            green,
            red,
            alpha,
        } = self.channels;
        let pixels = row.chunks_exact(self.pixel_len);
        for (pixel, out) in pixels.zip(out.chunks_exact_mut(BYTES_PER_PIXEL)) {
            let channel = |at: usize| pixel.get(at).copied().unwrap_or(0);
            let opacity = alpha.map_or(u8::MAX, channel);
            out.copy_from_slice(&[channel(blue), channel(green), channel(red), opacity]);
        }
    }

    /// The bytes of row `y`, counted from the top, without the padding.
    fn stored_row(&self, y: u32) -> Option<&'a [u8]> {
        if y >= self.height {
            return None;
        }
        let stored = if self.top_down {
            y
        } else {
            self.height - 1 - y
        };
        let start = stored as usize * self.stride;
        self.rows
            .get(start..start + self.width as usize * self.pixel_len)
    }

    /// Many programs write 32 bits a pixel and leave the fourth byte at
    /// zero, meaning nothing by it. Read as alpha, the whole picture
    /// would be invisible. A picture that is transparent everywhere is no
    /// picture, so alpha that is zero everywhere is taken as not there.
    ///
    /// This looks at every pixel, so it is apart from [`Dib::parse`]: do
    /// it before reading rows, and not while the clipboard is held open.
    pub fn without_unused_alpha(mut self) -> Self {
        let Some(alpha) = self.channels.alpha else {
            return self;
        };
        let used = (0..self.height)
            .filter_map(|y| self.stored_row(y))
            .any(|row| {
                row.chunks_exact(self.pixel_len)
                    .any(|pixel| pixel.get(alpha).is_some_and(|value| *value != 0))
            });
        if !used {
            self.channels.alpha = None;
        }
        self
    }
}

/// Finds the colours in a pixel. `None` for masks the app does not read:
/// anything but one whole byte for each colour.
fn channels(block: &[u8], header_len: usize, pixel_len: usize, masked: bool) -> Option<Channels> {
    if !masked {
        return Some(Channels {
            blue: 0,
            green: 1,
            red: 2,
            alpha: (pixel_len == 4).then_some(3),
        });
    }
    let byte_of = |mask: u32| {
        let shift = mask.trailing_zeros();
        (mask != 0 && mask >> shift == 0xff && shift % 8 == 0).then_some(shift as usize / 8)
    };
    let red = byte_of(u32_at(block, RED_MASK_AT)?)?;
    let green = byte_of(u32_at(block, RED_MASK_AT + 4)?)?;
    let blue = byte_of(u32_at(block, RED_MASK_AT + 8)?)?;
    if red == green || green == blue || blue == red {
        return None;
    }
    let alpha = if header_len == HEADER_LEN {
        // A plain header has no alpha mask. The byte no colour uses may
        // hold alpha all the same.
        Some(6 - red - green - blue)
    } else {
        match u32_at(block, ALPHA_MASK_AT)? {
            0 => None,
            mask => Some(byte_of(mask).filter(|at| ![red, green, blue].contains(at))?),
        }
    };
    Some(Channels {
        blue,
        green,
        red,
        alpha,
    })
}

/// Bytes of a picture written as a bitmap: the header and every row.
/// `None` for a picture too large for the format.
pub fn byte_len(width: u32, height: u32) -> Option<usize> {
    let rows = (width as usize)
        .checked_mul(BYTES_PER_PIXEL)?
        .checked_mul(height as usize)?;
    // The header states the size of the rows in 32 bits.
    u32::try_from(rows).ok()?;
    i32::try_from(width).ok()?;
    i32::try_from(height).ok()?;
    rows.checked_add(HEADER_LEN)
}

/// The header of a picture written as a bitmap: 32 bits a pixel, bottom
/// row first. That is the oldest and plainest layout, which every program
/// that pastes pictures reads.
pub fn header(width: u32, height: u32) -> Option<[u8; HEADER_LEN]> {
    let rows_len = u32::try_from(byte_len(width, height)? - HEADER_LEN).ok()?;
    let mut header = [0_u8; HEADER_LEN];
    let mut put = |at: usize, value: &[u8]| {
        if let Some(field) = header.get_mut(at..at + value.len()) {
            field.copy_from_slice(value);
        }
    };
    put(0, &(HEADER_LEN as u32).to_le_bytes());
    put(WIDTH_AT, &width.to_le_bytes());
    put(HEIGHT_AT, &height.to_le_bytes());
    put(PLANES_AT, &1_u16.to_le_bytes());
    put(BITS_AT, &32_u16.to_le_bytes());
    put(COMPRESSION_AT, &COMPRESSION_NONE.to_le_bytes());
    put(IMAGE_SIZE_AT, &rows_len.to_le_bytes());
    Some(header)
}

/// Copies rows of pixels, top row first, to their place in a bitmap that
/// [`header`] describes. `first_row` is the row the strip starts at,
/// counted from the top. Rows that do not fit are left out.
pub fn place_rows(bitmap: &mut [u8], width: u32, height: u32, first_row: u32, strip: &[u8]) {
    let row_len = width as usize * BYTES_PER_PIXEL;
    if row_len == 0 {
        return;
    }
    for (row, y) in strip.chunks_exact(row_len).zip(first_row..height) {
        // The bottom row comes first in the bitmap.
        let start = HEADER_LEN + (height - 1 - y) as usize * row_len;
        if let Some(place) = bitmap.get_mut(start..start + row_len) {
            place.copy_from_slice(row);
        }
    }
}

#[cfg(test)]
mod tests;
