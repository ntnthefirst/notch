//! Pictures on a canvas: the pixels of a thumbnail or of artwork, handed
//! to the render target once and drawn from there.

use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
    D2D1_EXTEND_MODE_CLAMP, ID2D1BitmapBrush,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::Result;

use super::Painter;
use super::painter::rounded;
use crate::geometry::{Rect, Size};
use crate::platform::bitmap::Pixels;

/// Resolution at which one pixel of a picture is one unit of the brush
/// that draws it.
const BASE_DPI: f32 = 96.0;
const BYTES_PER_PIXEL: u32 = 4;

/// A picture on the side of one render target, ready to be drawn. It
/// belongs to that render target: when the target is replaced, the
/// picture has to be handed over again.
pub struct Bitmap {
    brush: ID2D1BitmapBrush,
    size: Size,
}

impl Bitmap {
    /// Width and height in pixels of the picture.
    pub fn size(&self) -> Size {
        self.size
    }
}

impl Painter<'_> {
    /// Hands the pixels of a picture to the render target of this frame.
    pub fn upload(&self, pixels: &Pixels) -> Result<Bitmap> {
        let size = D2D_SIZE_U {
            width: pixels.width(),
            height: pixels.height(),
        };
        let properties = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: BASE_DPI,
            dpiY: BASE_DPI,
        };
        let bytes = pixels.bytes();
        let pitch = pixels.width() * BYTES_PER_PIXEL;
        // SAFETY: a painter only exists during a frame. `Pixels` holds
        // exactly `height` rows of `pitch` bytes, in the format named
        // above, and Direct2D copies them before the call returns.
        let bitmap = unsafe {
            self.target()
                .CreateBitmap(size, Some(bytes.as_ptr().cast()), pitch, &properties)
        }?;
        let sampling = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        };
        // SAFETY: the bitmap was just made by this render target, and the
        // properties outlive the call. Opacity and place are set for each
        // drawing, so the defaults do here.
        let brush = unsafe {
            self.target()
                .CreateBitmapBrush(&bitmap, Some(&sampling), None)
        }?;
        Ok(Bitmap {
            brush,
            size: Size::new(pixels.width() as f32, pixels.height() as f32),
        })
    }

    /// Draws the part `source` of a picture, in its own pixels, so that it
    /// fills `rect`, with corners of `radius`, and `opacity` opaque. A
    /// picture is drawn through a brush, so its corners are as smooth as
    /// those of any other shape.
    pub fn picture(&self, picture: &Bitmap, source: Rect, rect: Rect, radius: f32, opacity: f32) {
        if source.is_empty() || rect.is_empty() {
            return;
        }
        let (across, down) = (
            rect.width() / source.width(),
            rect.height() / source.height(),
        );
        let place = Matrix3x2 {
            M11: across,
            M12: 0.0,
            M21: 0.0,
            M22: down,
            M31: rect.left() - source.left() * across,
            M32: rect.top() - source.top() * down,
        };
        // SAFETY: a painter only exists during a frame. The brush is a
        // live COM object of this render target, and the matrix and the
        // rectangle outlive the calls.
        unsafe {
            picture.brush.SetTransform(&place);
            picture.brush.SetOpacity(opacity.clamp(0.0, 1.0));
            self.target()
                .FillRoundedRectangle(&rounded(rect, radius), &picture.brush);
        }
    }
}

// The pixels need an image in memory, which only the dev tooling has.
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests {
    use super::*;
    use crate::dev::offscreen::{Offscreen, Pixel};
    use crate::render::Painter;

    const SIDE: f32 = 40.0;

    /// A picture of two by two pixels: red and green above blue and white.
    fn quarters() -> Pixels {
        let bgra = [
            [0, 0, 255, 255],
            [0, 255, 0, 255],
            [255, 0, 0, 255],
            [255, 255, 255, 255],
        ];
        Pixels::new(2, 2, bgra.concat()).unwrap()
    }

    fn solid(r: u8, g: u8, b: u8) -> Pixel {
        Pixel { r, g, b, a: 255 }
    }

    #[test]
    fn a_picture_fills_its_place_and_leaves_round_corners_open() {
        let offscreen = Offscreen::new().unwrap();
        let target = offscreen.target(Size::new(SIDE, SIDE), 1.0).unwrap();
        target
            .draw(|canvas| {
                let painter = Painter::new(canvas)?;
                let picture = painter.upload(&quarters())?;
                assert_eq!(picture.size(), Size::new(2.0, 2.0));
                let whole = Rect::new(0.0, 0.0, 2.0, 2.0);
                painter.picture(&picture, whole, Rect::new(4.0, 4.0, 32.0, 32.0), 12.0, 1.0);
                Ok(())
            })
            .unwrap();
        let pixels = target.pixels().unwrap();
        // Each quarter has its own colour, well away from the others.
        assert_eq!(pixels.get(8, 8), Some(solid(255, 0, 0)));
        assert_eq!(pixels.get(31, 8), Some(solid(0, 255, 0)));
        assert_eq!(pixels.get(8, 31), Some(solid(0, 0, 255)));
        assert_eq!(pixels.get(31, 31), Some(solid(255, 255, 255)));
        for (x, y) in [(4, 4), (35, 4), (4, 35), (35, 35), (2, 20)] {
            assert_eq!(pixels.get(x, y), Some(Pixel::TRANSPARENT), "{x},{y}");
        }
    }

    #[test]
    fn a_part_of_a_picture_can_fill_the_place_at_any_opacity() {
        let offscreen = Offscreen::new().unwrap();
        let target = offscreen.target(Size::new(SIDE, SIDE), 1.0).unwrap();
        target
            .draw(|canvas| {
                let painter = Painter::new(canvas)?;
                let picture = painter.upload(&quarters())?;
                // Only the green pixel, half as opaque.
                let green = Rect::new(1.0, 0.0, 1.0, 1.0);
                painter.picture(&picture, green, Rect::new(0.0, 0.0, SIDE, SIDE), 0.0, 0.5);
                Ok(())
            })
            .unwrap();
        let pixels = target.pixels().unwrap();
        // Towards the outer corner of the picture: enlarged this much, the
        // pixels beside the part shade into it everywhere else.
        let green = pixels.get(30, 10).unwrap();
        assert_eq!((green.r, green.b), (0, 0));
        assert!((120..=135).contains(&green.a), "{green:?}");
    }
}
