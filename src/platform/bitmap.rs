//! Pictures as plain bytes, and their way in and out of the bitmaps that
//! the shell works with.

use std::fmt;

use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, E_OUTOFMEMORY, HANDLE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC,
};
use windows::core::Result;

use crate::appicons::gray::scale_if_straight;

const BYTES_PER_PIXEL: usize = 4;
/// Offsets of the colours and of alpha within one pixel.
const COLOURS: std::ops::Range<usize> = 0..3;
const ALPHA: usize = 3;
/// Longest side of a picture, in pixels. Far beyond any thumbnail, and
/// small enough that a wrong size fails cleanly instead of exhausting
/// memory.
const MAX_SIDE: u32 = 8_192;

/// A picture in memory: rows from the top, four bytes per pixel in the
/// order blue, green, red, alpha, with the colours already multiplied by
/// alpha. That is the form Direct2D and the shell both take as it is.
#[derive(Clone, PartialEq, Eq)]
pub struct Pixels {
    width: u32,
    height: u32,
    bgra: Vec<u8>,
}

impl Pixels {
    /// Wraps the bytes of a picture. Gives nothing when the size is zero,
    /// too large, or not what the number of bytes says. A colour that is
    /// brighter than its alpha allows is brought down to it, so that what
    /// this type holds is always premultiplied.
    pub fn new(width: u32, height: u32, mut bgra: Vec<u8>) -> Option<Self> {
        let sides = 1..=MAX_SIDE;
        if !sides.contains(&width) || !sides.contains(&height) {
            return None;
        }
        if bgra.len() != width as usize * height as usize * BYTES_PER_PIXEL {
            return None;
        }
        for pixel in bgra.chunks_exact_mut(BYTES_PER_PIXEL) {
            let alpha = pixel[ALPHA];
            for colour in &mut pixel[COLOURS] {
                *colour = (*colour).min(alpha);
            }
        }
        Some(Self {
            width,
            height,
            bgra,
        })
    }

    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, row after row from the top, without padding.
    pub fn bytes(&self) -> &[u8] {
        &self.bgra
    }
}

// A picture can be of anything the user has. Only its size is printed.
impl fmt::Debug for Pixels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Pixels({}x{})", self.width, self.height)
    }
}

/// Gives a picture without any alpha the alpha it means. Bitmaps of
/// pictures that have no transparency, such as photos, often come with
/// the alpha bytes left at zero. Read as they are they would be invisible.
fn opaque_if_alpha_is_unused(bgra: &mut [u8]) {
    let pixels = || bgra.chunks_exact(BYTES_PER_PIXEL);
    let no_alpha = pixels().all(|pixel| pixel[ALPHA] == 0);
    let some_colour = pixels().any(|pixel| pixel[COLOURS].iter().any(|colour| *colour != 0));
    if no_alpha && some_colour {
        for pixel in bgra.chunks_exact_mut(BYTES_PER_PIXEL) {
            pixel[ALPHA] = u8::MAX;
        }
    }
}

/// A picture from the bytes of a bitmap of the shell. A thumbnail has its
/// colours scaled by the alpha, but the icon the shell gives for a file
/// without one mostly does not. Cut down to the alpha instead of scaled,
/// its soft edges would light up.
fn from_shell(width: u32, height: u32, mut bgra: Vec<u8>) -> Option<Pixels> {
    opaque_if_alpha_is_unused(&mut bgra);
    scale_if_straight(&mut bgra);
    Pixels::new(width, height, bgra)
}

/// How GDI is told about 32-bit pixels in rows from the top.
fn top_down(width: u32, height: u32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            // A negative height asks for the top row first.
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// A GDI bitmap that is deleted when this value is dropped.
pub(super) struct Bitmap(HBITMAP);

impl Bitmap {
    /// Takes over a bitmap.
    ///
    /// # Safety
    ///
    /// `handle` must be a live bitmap that nobody else deletes and that
    /// is not selected into a device context.
    pub(super) const unsafe fn owning(handle: HBITMAP) -> Self {
        Self(handle)
    }

    /// A bitmap with these pixels, in the form the shell wants for the
    /// picture of a drag.
    pub(super) fn from_pixels(pixels: &Pixels) -> Result<Self> {
        let info = top_down(pixels.width, pixels.height);
        let mut bits = std::ptr::null_mut();
        // SAFETY: the description outlives the call and `bits` is valid
        // for a write. No device context is needed for true colour, and
        // without a file mapping the system allocates the memory.
        let handle = unsafe {
            CreateDIBSection(
                HDC::default(),
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                HANDLE::default(),
                0,
            )
        }?;
        let bitmap = Self(handle);
        if bits.is_null() {
            return Err(E_OUTOFMEMORY.into());
        }
        let bytes = pixels.bytes();
        // SAFETY: the bitmap was created just above for exactly this
        // width and height at four bytes a pixel, which is the length of
        // `bytes`, and nothing else refers to its memory yet.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), bits.cast::<u8>(), bytes.len()) };
        Ok(bitmap)
    }

    /// The pixels of the bitmap.
    pub(super) fn to_pixels(&self) -> Result<Pixels> {
        let (width, height, bgra) = self.to_bgra()?;
        from_shell(width, height, bgra).ok_or(E_FAIL.into())
    }

    /// The width, the height and the bytes of the bitmap as it holds
    /// them: rows from the top, four bytes per pixel in the order blue,
    /// green, red, alpha. Whether the colours are multiplied by alpha is
    /// up to whoever made the bitmap.
    pub(super) fn to_bgra(&self) -> Result<(u32, u32, Vec<u8>)> {
        let mut described = BITMAP::default();
        let room = size_of::<BITMAP>() as i32;
        // SAFETY: the bitmap is alive, and the buffer is writable for
        // the size passed along with it.
        let filled = unsafe { GetObjectW(self.0, room, Some((&raw mut described).cast())) };
        let width = u32::try_from(described.bmWidth).unwrap_or(0);
        let height = described.bmHeight.unsigned_abs();
        let sides = 1..=MAX_SIDE;
        if filled == 0 || !sides.contains(&width) || !sides.contains(&height) {
            return Err(E_INVALIDARG.into());
        }
        let mut bgra = vec![0_u8; width as usize * height as usize * BYTES_PER_PIXEL];
        let mut info = top_down(width, height);
        let context = MemoryContext::new()?;
        // SAFETY: the bitmap and the device context are alive, the
        // bitmap is not selected into any context, and the buffer holds
        // the `height` rows of `width` 32-bit pixels that `info` asks for.
        let rows = unsafe {
            GetDIBits(
                context.0,
                self.0,
                0,
                height,
                Some(bgra.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            )
        };
        if u32::try_from(rows) != Ok(height) {
            return Err(E_FAIL.into());
        }
        Ok((width, height, bgra))
    }

    pub(super) const fn handle(&self) -> HBITMAP {
        self.0
    }

    /// Gives the bitmap away: whoever takes the handle deletes it.
    pub(super) fn release(self) -> HBITMAP {
        let handle = self.0;
        std::mem::forget(self);
        handle
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: the bitmap is owned by this value, is not selected
        // into a device context, and is not used after this.
        let _ = unsafe { DeleteObject(self.0) };
    }
}

/// A device context in memory, which reading a bitmap needs to exist.
struct MemoryContext(HDC);

impl MemoryContext {
    fn new() -> Result<Self> {
        // SAFETY: the call has no preconditions; without a context to be
        // compatible with it follows the screen.
        let context = unsafe { CreateCompatibleDC(HDC::default()) };
        if context.is_invalid() {
            return Err(E_OUTOFMEMORY.into());
        }
        Ok(Self(context))
    }
}

impl Drop for MemoryContext {
    fn drop(&mut self) {
        // SAFETY: the context was created by this value and is not used
        // after this.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture whose pixels all differ, so a flipped or shifted copy
    /// cannot pass for the original.
    fn sample(width: u32, height: u32) -> Pixels {
        let count = width as usize * height as usize;
        let bgra = (0..count).flat_map(|index| {
            let alpha = 128 + (index % 128) as u8;
            [index as u8 % alpha, (index / 3) as u8 % alpha, 7, alpha]
        });
        Pixels::new(width, height, bgra.collect()).unwrap()
    }

    #[test]
    fn a_picture_needs_a_size_that_matches_its_bytes() {
        assert!(Pixels::new(2, 3, vec![0; 24]).is_some());
        assert!(Pixels::new(2, 3, vec![0; 23]).is_none());
        assert!(Pixels::new(2, 3, vec![0; 28]).is_none());
        assert!(Pixels::new(0, 3, Vec::new()).is_none());
        assert!(Pixels::new(3, 0, Vec::new()).is_none());
        assert!(Pixels::new(MAX_SIDE + 1, 1, Vec::new()).is_none());
    }

    #[test]
    fn colours_never_exceed_their_alpha() {
        let pixels = Pixels::new(2, 1, vec![200, 100, 50, 100, 9, 9, 9, 0]).unwrap();
        assert_eq!(pixels.bytes(), [100, 100, 50, 100, 0, 0, 0, 0]);
        assert_eq!((pixels.width(), pixels.height()), (2, 1));
    }

    #[test]
    fn unused_alpha_becomes_opaque() {
        let mut photo = [10, 20, 30, 0, 0, 0, 0, 0];
        opaque_if_alpha_is_unused(&mut photo);
        assert_eq!(photo, [10, 20, 30, 255, 0, 0, 0, 255]);
    }

    #[test]
    fn real_alpha_and_real_emptiness_are_left_alone() {
        let mut cut_out = [10, 20, 30, 40, 0, 0, 0, 0];
        opaque_if_alpha_is_unused(&mut cut_out);
        assert_eq!(cut_out, [10, 20, 30, 40, 0, 0, 0, 0]);

        let mut nothing = [0_u8; 8];
        opaque_if_alpha_is_unused(&mut nothing);
        assert_eq!(nothing, [0; 8]);
    }

    #[test]
    fn a_half_transparent_edge_of_an_icon_does_not_light_up() {
        // A white and a gray pixel, both half there, colours unscaled.
        let straight = vec![255, 255, 255, 128, 100, 100, 100, 128];
        let pixels = from_shell(2, 1, straight).unwrap();
        assert_eq!(pixels.bytes(), [128, 128, 128, 128, 50, 50, 50, 128]);
        // What is scaled already is not scaled a second time.
        let again = from_shell(2, 1, pixels.bytes().to_vec()).unwrap();
        assert_eq!(again, pixels);
    }

    #[test]
    fn a_picture_survives_the_way_through_a_bitmap() {
        for (width, height) in [(1, 1), (5, 3), (64, 48)] {
            let pixels = sample(width, height);
            let bitmap = Bitmap::from_pixels(&pixels).unwrap();
            assert!(!bitmap.handle().is_invalid());
            assert_eq!(bitmap.to_pixels().unwrap(), pixels);
        }
    }

    #[test]
    fn a_bitmap_that_was_given_away_is_no_longer_ours_to_delete() {
        let bitmap = Bitmap::from_pixels(&sample(4, 4)).unwrap();
        let handle = bitmap.release();
        // SAFETY: the handle was just released to this test, which now
        // owns the bitmap.
        let again = unsafe { Bitmap::owning(handle) };
        assert_eq!(again.to_pixels().unwrap(), sample(4, 4));
    }

    #[test]
    fn a_handle_that_is_no_bitmap_is_an_error() {
        // SAFETY: a null handle is never deleted twice or used: every
        // call on it fails.
        let nothing = unsafe { Bitmap::owning(HBITMAP::default()) };
        assert!(nothing.to_pixels().is_err());
    }

    #[test]
    fn printing_a_picture_shows_only_its_size() {
        assert_eq!(format!("{:?}", sample(5, 3)), "Pixels(5x3)");
    }
}
