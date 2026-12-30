//! The picture of a track, from the file its player hands over: any kind
//! Windows can read, no larger than the panel shows it.
//!
//! Bytes in, pixels out: no file and no window. It takes a while for a
//! large picture, so it is for a thread of its own.

use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::core::{Error, Result};

use super::bitmap::Pixels;
use super::com::{Apartment, Threading};
use super::wic::{self, pixels::fit};

const BYTES_PER_PIXEL: u32 = 4;
/// A file of a few kilobytes can claim to be larger than any picture is,
/// and unpacking it would keep a core busy for minutes.
const PIXELS_MAX: u64 = 64_000_000;

/// Unpacks the picture in `file` and brings it down until neither side is
/// longer than `longest` pixels. A smaller one keeps its size.
pub fn decode(file: &[u8], longest: u32) -> Result<Pixels> {
    // Declared first, so COM stays usable until everything else is gone.
    let _com = Apartment::enter(Threading::Multi)?;
    let factory = wic::factory()?;
    let invalid = || Error::from(E_INVALIDARG);
    let mut size = (0, 0);
    // SAFETY: every object is a live COM object and every pointer is to a
    // local that outlives its call. The stream reads from `file` without
    // copying it, and nothing that reads from it leaves this function.
    let frame = unsafe {
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(file)?;
        let decoder = factory.CreateDecoderFromStream(
            &stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        frame.GetSize(&mut size.0, &mut size.1)?;
        frame
    };
    if u64::from(size.0) * u64::from(size.1) > PIXELS_MAX {
        return Err(invalid());
    }
    let (width, height) = fit(size, (longest, longest));
    let stride = width.checked_mul(BYTES_PER_PIXEL).ok_or_else(invalid)?;
    let length = stride.checked_mul(height).ok_or_else(invalid)?;
    let mut bgra = vec![0; length as usize];
    // SAFETY: as above. The component checks the size of the picture
    // against the length of `bgra`, which it is given.
    unsafe {
        let pixels = factory.CreateFormatConverter()?;
        pixels.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let scaled = factory.CreateBitmapScaler()?;
        scaled.Initialize(&pixels, width, height, WICBitmapInterpolationModeFant)?;
        scaled.CopyPixels(std::ptr::null(), stride, &mut bgra)?;
    }
    Pixels::new(width, height, bgra).ok_or_else(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::png::Codec;

    /// A PNG file in one colour.
    fn file(width: u32, height: u32, colour: [u8; 4]) -> Vec<u8> {
        let codec = Codec::new().unwrap();
        let mut writer = codec.writer(width, height).unwrap();
        let count = (width * height) as usize;
        writer.rows(&colour.repeat(count)).unwrap();
        writer.finish().unwrap()
    }

    #[test]
    fn a_large_picture_comes_out_as_large_as_it_shows() {
        let picture = decode(&file(640, 320, [10, 20, 200, 255]), 100).unwrap();
        assert_eq!((picture.width(), picture.height()), (100, 50));
        let middle = &picture.bytes()[4 * 2_550..][..4];
        assert_eq!(middle, [10, 20, 200, 255]);
    }

    #[test]
    fn a_small_picture_keeps_its_size_and_what_is_clear_stays_clear() {
        let picture = decode(&file(3, 2, [90, 90, 90, 0]), 100).unwrap();
        assert_eq!((picture.width(), picture.height()), (3, 2));
        assert!(picture.bytes().iter().all(|byte| *byte == 0));
    }

    #[test]
    fn what_is_no_picture_is_an_error() {
        assert!(decode(b"", 100).is_err());
        assert!(decode(b"no picture at all", 100).is_err());
        let whole = file(64, 64, [1, 2, 3, 255]);
        assert!(decode(&whole[..20], 100).is_err());
    }
}
