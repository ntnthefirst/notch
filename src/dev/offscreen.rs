//! Images drawn in memory: no window, no graphics card, no file.
//!
//! Direct2D draws into a WIC bitmap with its software rasteriser, so the
//! same scene gives the same pixels on every machine. WIC then encodes the
//! bitmap as PNG, also in memory.

use windows::Win32::Foundation::{E_INVALIDARG, E_OUTOFMEMORY};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, ID2D1RenderTarget,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICImagingFactory, WICBitmapCacheOnLoad,
    WICBitmapEncoderNoCache,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, IStream, STREAM_SEEK_END, STREAM_SEEK_SET,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, Result};

use crate::geometry::Size;
use crate::platform::com::{Apartment, Threading};
use crate::render::{self, Canvas, Factory};

/// Resolution at which one DIP is one pixel.
const BASE_DPI: f32 = 96.0;
/// Largest side of an image, in pixels. Far beyond any scene, and small
/// enough that a wrong size fails cleanly instead of exhausting memory.
const MAX_SIDE: f32 = 16_384.0;
const BYTES_PER_PIXEL: u32 = 4;

/// What drawing off screen needs. Create one per thread and reuse it.
pub struct Offscreen {
    factory: Factory,
    wic: IWICImagingFactory,
    // Declared last, so COM stays usable until the objects above are gone.
    _com: Apartment,
}

impl Offscreen {
    pub fn new() -> Result<Self> {
        let com = Apartment::enter(Threading::Multi)?;
        // SAFETY: COM is initialised on this thread, by `com` above, and the
        // class id is a valid GUID.
        let wic =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }?;
        Ok(Self {
            factory: Factory::new()?,
            wic,
            _com: com,
        })
    }

    /// A transparent image of `size` DIPs, at `scale` pixels per DIP.
    pub fn target(&self, size: Size, scale: f32) -> Result<Target<'_>> {
        let width = pixel_count(size.width, scale)?;
        let height = pixel_count(size.height, scale)?;
        // SAFETY: the WIC factory is a live COM object and the pixel format
        // is a valid GUID.
        let bitmap = unsafe {
            self.wic.CreateBitmap(
                width,
                height,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )
        }?;
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: BASE_DPI * scale,
            dpiY: BASE_DPI * scale,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        // SAFETY: the bitmap is a live COM object in the pixel format the
        // properties name, and the properties outlive the call.
        let target = unsafe {
            self.factory
                .raw()
                .CreateWicBitmapRenderTarget(&bitmap, &properties)
        }?;
        Ok(Target {
            owner: self,
            bitmap,
            target,
            width,
            height,
        })
    }
}

/// The number of pixels that `dips` cover at `scale`, when that is a usable
/// image side.
fn pixel_count(dips: f32, scale: f32) -> Result<u32> {
    let exact = (dips * scale).ceil();
    if scale > 0.0 && (1.0..=MAX_SIDE).contains(&exact) {
        // In range and whole, so the conversion is exact.
        Ok(exact as u32)
    } else {
        Err(Error::from(E_INVALIDARG))
    }
}

/// An image in memory that can be drawn on, read back and saved as PNG.
pub struct Target<'a> {
    owner: &'a Offscreen,
    bitmap: IWICBitmap,
    target: ID2D1RenderTarget,
    width: u32,
    height: u32,
}

impl Target<'_> {
    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Draws one frame on the image, on top of what is already there.
    pub fn draw<T>(&self, paint: impl FnOnce(&Canvas<'_>) -> Result<T>) -> Result<T> {
        render::draw(&self.owner.factory, &self.target, paint)
    }

    /// A copy of the pixels as they are now.
    pub fn pixels(&self) -> Result<Pixels> {
        let stride = self.width * BYTES_PER_PIXEL;
        let mut bgra = vec![0_u8; stride as usize * self.height as usize];
        // SAFETY: with no rectangle the whole bitmap is copied, and the
        // buffer holds exactly `height` rows of `stride` bytes.
        unsafe { self.bitmap.CopyPixels(std::ptr::null(), stride, &mut bgra) }?;
        Ok(Pixels {
            width: self.width,
            height: self.height,
            bgra,
        })
    }

    /// The image as a PNG file, kept in memory.
    pub fn png(&self) -> Result<Vec<u8>> {
        // SAFETY: with no initial content the call has no preconditions.
        let stream = unsafe { SHCreateMemStream(None) }.ok_or(Error::from(E_OUTOFMEMORY))?;
        self.encode_png(&stream)?;
        read_all(&stream)
    }

    fn encode_png(&self, stream: &IStream) -> Result<()> {
        let wic = &self.owner.wic;
        // PNG stores alpha apart from the colour. WIC converts the
        // premultiplied bitmap while it writes the frame.
        let mut format = GUID_WICPixelFormat32bppBGRA;
        // SAFETY: every object is a live COM object and every pointer is
        // to a local that outlives its call. The calls follow the order
        // WIC requires: initialise the encoder, set up one frame, write
        // it, commit the frame, commit the encoder.
        unsafe {
            let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or(Error::from(E_OUTOFMEMORY))?;
            frame.Initialize(None)?;
            frame.SetSize(self.width, self.height)?;
            frame.SetPixelFormat(&mut format)?;
            frame.WriteSource(&self.bitmap, std::ptr::null())?;
            frame.Commit()?;
            encoder.Commit()
        }
    }
}

/// Everything written to a memory stream so far.
fn read_all(stream: &IStream) -> Result<Vec<u8>> {
    let mut length = 0_u64;
    // SAFETY: the stream is a live COM object and `length` is valid for
    // the write.
    unsafe {
        stream.Seek(0, STREAM_SEEK_END, Some(&mut length))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
    }
    let wanted = u32::try_from(length).map_err(|_| Error::from(E_OUTOFMEMORY))?;
    let mut bytes = vec![0_u8; wanted as usize];
    let mut read = 0_u32;
    // SAFETY: the buffer holds `wanted` bytes, which is what the call may
    // write at most, and `read` is valid for the write.
    unsafe { stream.Read(bytes.as_mut_ptr().cast(), wanted, Some(&mut read)) }.ok()?;
    bytes.truncate(read as usize);
    Ok(bytes)
}

/// A copy of an image: one pixel after another, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    width: u32,
    height: u32,
    bgra: Vec<u8>,
}

impl Pixels {
    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixel in column `x` of row `y`, or `None` outside the image.
    pub fn get(&self, x: u32, y: u32) -> Option<Pixel> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let start = (y as usize * self.width as usize + x as usize) * BYTES_PER_PIXEL as usize;
        match self.bgra.get(start..start + BYTES_PER_PIXEL as usize)? {
            &[b, g, r, a] => Some(Pixel { r, g, b, a }),
            _ => None,
        }
    }
}

/// One pixel. The colour is premultiplied: already scaled by `a`, so a
/// fully transparent pixel is all zeroes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pixel {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Pixel {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Color;

    const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

    #[test]
    fn a_new_image_is_transparent() {
        let offscreen = Offscreen::new().unwrap();
        let target = offscreen.target(Size::new(4.0, 3.0), 1.0).unwrap();
        let pixels = target.pixels().unwrap();
        assert_eq!((pixels.width(), pixels.height()), (4, 3));
        for y in 0..3 {
            for x in 0..4 {
                assert_eq!(pixels.get(x, y), Some(Pixel::TRANSPARENT));
            }
        }
    }

    #[test]
    fn the_scale_sets_the_pixel_size_and_rounds_up() {
        let offscreen = Offscreen::new().unwrap();
        let target = offscreen.target(Size::new(5.0, 3.0), 1.5).unwrap();
        assert_eq!((target.width(), target.height()), (8, 5));
    }

    #[test]
    fn drawing_reaches_the_pixels_in_the_right_channels() {
        let offscreen = Offscreen::new().unwrap();
        let target = offscreen.target(Size::new(2.0, 2.0), 2.0).unwrap();
        target
            .draw(|canvas| {
                assert_eq!(canvas.size(), Size::new(2.0, 2.0));
                canvas.clear(Color::rgb(255, 128, 0));
                Ok(())
            })
            .unwrap();
        let pixel = target.pixels().unwrap().get(3, 3).unwrap();
        assert_eq!((pixel.r, pixel.g, pixel.b, pixel.a), (255, 128, 0, 255));
    }

    #[test]
    fn pixels_outside_the_image_do_not_exist() {
        let offscreen = Offscreen::new().unwrap();
        let pixels = offscreen
            .target(Size::new(2.0, 2.0), 1.0)
            .unwrap()
            .pixels()
            .unwrap();
        assert_eq!(pixels.get(2, 0), None);
        assert_eq!(pixels.get(0, 2), None);
    }

    #[test]
    fn the_png_starts_with_the_png_signature() {
        let offscreen = Offscreen::new().unwrap();
        let png = offscreen
            .target(Size::new(8.0, 8.0), 1.0)
            .unwrap()
            .png()
            .unwrap();
        assert_eq!(png.get(..8), Some(&PNG_SIGNATURE[..]));
    }

    #[test]
    fn sizes_that_make_no_image_are_refused() {
        let offscreen = Offscreen::new().unwrap();
        for (size, scale) in [
            (Size::new(0.0, 4.0), 1.0),
            (Size::new(4.0, -1.0), 1.0),
            (Size::new(4.0, 4.0), 0.0),
            (Size::new(4.0, f32::NAN), 1.0),
            (Size::new(4.0, 4.0), f32::INFINITY),
            (Size::new(1.0e9, 4.0), 1.0),
        ] {
            assert!(
                offscreen.target(size, scale).is_err(),
                "{size:?} at {scale}"
            );
        }
    }
}
