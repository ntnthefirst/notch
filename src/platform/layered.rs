//! The picture a layered window shows.
//!
//! A layered window has no paint cycle. It is handed a finished picture in
//! which every pixel carries its own opacity, and Windows blends that over
//! whatever lies below. Where the picture is fully transparent the window
//! is not there at all for the mouse: clicks and drags reach the window
//! underneath, also when that belongs to another program.
//!
//! The picture lives in memory of this process, and Direct2D draws straight
//! into it with its software rasteriser. That needs no graphics device, so
//! it costs little memory and nothing while no surface exists.

use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, E_INVALIDARG, HANDLE, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, ID2D1DCRenderTarget,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    HGDIOBJ, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::{Error, Result};

use super::display::BASE_DPI;
use super::px::{PxPoint, PxSize};
use super::window::WindowId;
use crate::render::{self, Canvas, Factory};

/// Largest side of a surface, in pixels: far beyond any monitor, and small
/// enough that a wrong size fails cleanly instead of exhausting memory.
const MAX_SIDE: i32 = 16_384;
const BITS_PER_PIXEL: u16 = 32;

/// A device context in memory, deleted on drop.
struct MemoryDc(HDC);

impl Drop for MemoryDc {
    fn drop(&mut self) {
        // SAFETY: the context was created by this value and is not used
        // after this.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

/// A bitmap, deleted on drop.
struct Bitmap(HBITMAP);

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: the bitmap was created by this value and is no longer
        // selected into any context when this runs.
        let _ = unsafe { DeleteObject(self.0) };
    }
}

/// A transparent picture to draw the next frame of a window on.
pub struct Surface {
    // Declared in the order they have to go: the render target lets go of
    // the context, then the bitmap, then the context itself.
    target: ID2D1DCRenderTarget,
    _bitmap: Bitmap,
    dc: MemoryDc,
    /// The bitmap the context came with, put back before the context goes.
    stock: HGDIOBJ,
    size: PxSize,
    #[cfg(feature = "dev")]
    bits: *const u8,
}

impl Surface {
    /// A surface of `size` pixels on which one DIP is `scale` pixels.
    pub fn new(factory: &Factory, size: PxSize, scale: f32) -> Result<Self> {
        let usable = |side: i32| (1..=MAX_SIDE).contains(&side);
        if !usable(size.width) || !usable(size.height) || !(scale > 0.0 && scale.is_finite()) {
            return Err(Error::from(E_INVALIDARG));
        }
        // SAFETY: with no context to match, the call makes one that fits
        // the screen.
        let dc = MemoryDc(unsafe { CreateCompatibleDC(HDC::default()) });
        if dc.0.is_invalid() {
            return Err(Error::from_win32());
        }
        let (bitmap, bits) = create_bitmap(&dc, size)?;
        // SAFETY: both handles are alive. The bitmap stays selected until
        // `drop` puts the returned one back.
        let stock = unsafe { SelectObject(dc.0, bitmap.0) };
        let target = create_target(factory, &dc, size, scale).inspect_err(|_| {
            // SAFETY: undoes the selection above, so the bitmap can go.
            unsafe { SelectObject(dc.0, stock) };
        })?;
        #[cfg(not(feature = "dev"))]
        let _ = bits;
        Ok(Self {
            target,
            _bitmap: bitmap,
            dc,
            stock,
            size,
            #[cfg(feature = "dev")]
            bits: bits.cast_const().cast::<u8>(),
        })
    }

    pub fn size(&self) -> PxSize {
        self.size
    }

    /// The context that holds the picture, for a window that paints it
    /// itself.
    pub(super) fn dc(&self) -> HDC {
        self.dc.0
    }

    /// Draws one frame on the surface, on top of what is already there.
    pub fn draw<T>(
        &self,
        factory: &Factory,
        paint: impl FnOnce(&Canvas<'_>) -> Result<T>,
    ) -> Result<T> {
        render::draw(factory, &self.target, paint)
    }

    /// Makes `window` show this picture, with its top-left corner at
    /// `origin` on the desktop. The window takes the size of the surface.
    pub fn show_on(&self, window: WindowId, origin: PxPoint) -> Result<()> {
        let position = POINT {
            x: origin.x,
            y: origin.y,
        };
        let size = SIZE {
            cx: self.size.width,
            cy: self.size.height,
        };
        let source = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: u8::MAX,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: the context is alive and holds a bitmap of exactly
        // `size`, with colours already scaled by their opacity as this
        // blend expects. Every pointer is to a local that outlives the
        // call, and the call checks the window itself.
        unsafe {
            UpdateLayeredWindow(
                window.hwnd(),
                HDC::default(),
                Some(&position),
                Some(&size),
                self.dc.0,
                Some(&source),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }

    /// How opaque the pixel in column `x` of row `y` is: 0 lets the mouse
    /// through. Nothing outside the surface.
    #[cfg(feature = "dev")]
    pub fn opacity_at(&self, x: i32, y: i32) -> Option<u8> {
        self.pixel_at(x, y).map(|[.., opacity]| opacity)
    }

    /// The blue, green, red and opacity of a pixel, for a test.
    #[cfg(feature = "dev")]
    pub fn pixel_at(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if x < 0 || y < 0 || x >= self.size.width || y >= self.size.height {
            return None;
        }
        let pixel = y as usize * self.size.width as usize + x as usize;
        // SAFETY: the bitmap holds `width * height` pixels of four bytes
        // each, top row first, for as long as this surface lives, and the
        // pixel was just checked to be one of them. Single bytes need no
        // alignment.
        Some(unsafe { *self.bits.add(pixel * 4).cast::<[u8; 4]>() })
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: both handles are alive until the fields are dropped,
        // which happens after this.
        unsafe { SelectObject(self.dc.0, self.stock) };
    }
}

/// A bitmap of `size` with opacity, top row first, and where its pixels are.
fn create_bitmap(dc: &MemoryDc, size: PxSize) -> Result<(Bitmap, *mut c_void)> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size.width,
            // A negative height puts the top row first.
            biHeight: -size.height,
            biPlanes: 1,
            biBitCount: BITS_PER_PIXEL,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: the description outlives the call and `bits` is valid for
    // the write. With no file mapping Windows allocates the pixels itself.
    let bitmap =
        unsafe { CreateDIBSection(dc.0, &info, DIB_RGB_COLORS, &mut bits, HANDLE::default(), 0) }?;
    Ok((Bitmap(bitmap), bits))
}

/// A Direct2D render target that draws into the bitmap selected into `dc`.
fn create_target(
    factory: &Factory,
    dc: &MemoryDc,
    size: PxSize,
    scale: f32,
) -> Result<ID2D1DCRenderTarget> {
    let properties = D2D1_RENDER_TARGET_PROPERTIES {
        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: BASE_DPI as f32 * scale,
        dpiY: BASE_DPI as f32 * scale,
        usage: D2D1_RENDER_TARGET_USAGE_NONE,
        minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
    };
    let area = RECT {
        left: 0,
        top: 0,
        right: size.width,
        bottom: size.height,
    };
    // SAFETY: the factory is a live COM object and the properties outlive
    // the call. The context holds a bitmap in the pixel format the
    // properties name, and `area` lies within it.
    unsafe {
        let target = factory.raw().CreateDCRenderTarget(&properties)?;
        target.BindDC(dc.0, &area)?;
        Ok(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_that_make_no_picture_are_refused() {
        let factory = Factory::new().unwrap();
        for (size, scale) in [
            (PxSize::new(0, 10), 1.0),
            (PxSize::new(10, -1), 1.0),
            (PxSize::new(MAX_SIDE + 1, 10), 1.0),
            (PxSize::new(10, 10), 0.0),
            (PxSize::new(10, 10), f32::NAN),
        ] {
            assert!(Surface::new(&factory, size, scale).is_err(), "{size:?}");
        }
    }

    #[test]
    fn drawing_works_in_dips_at_the_scale_of_the_surface() {
        let factory = Factory::new().unwrap();
        let surface = Surface::new(&factory, PxSize::new(30, 15), 1.5).unwrap();
        assert_eq!(surface.size(), PxSize::new(30, 15));
        let seen = surface.draw(&factory, |canvas| Ok(canvas.size())).unwrap();
        assert_eq!((seen.width, seen.height), (20.0, 10.0));
    }

    #[cfg(feature = "dev")]
    #[test]
    fn a_new_surface_is_transparent_and_drawing_makes_it_opaque() {
        use crate::theme::Color;

        let factory = Factory::new().unwrap();
        let surface = Surface::new(&factory, PxSize::new(8, 4), 1.0).unwrap();
        assert_eq!(surface.opacity_at(0, 0), Some(0));
        assert_eq!(surface.opacity_at(7, 3), Some(0));
        surface
            .draw(&factory, |canvas| {
                canvas.clear(Color::rgb(0, 0, 0));
                Ok(())
            })
            .unwrap();
        assert_eq!(surface.opacity_at(0, 0), Some(u8::MAX));
        assert_eq!(surface.opacity_at(7, 3), Some(u8::MAX));
        assert_eq!(surface.opacity_at(8, 0), None);
        assert_eq!(surface.opacity_at(0, -1), None);
    }
}
