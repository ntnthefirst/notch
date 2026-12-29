//! The surface features draw on.

use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::core::Result;

use super::Factory;
use crate::geometry::{Point, Size, Step};
use crate::theme::Color;

/// One frame in progress on a render target. All coordinates are in DIPs;
/// the render target maps them to pixels with its own scale.
pub struct Canvas<'a> {
    pub(super) factory: &'a Factory,
    pub(super) target: &'a ID2D1RenderTarget,
}

impl Canvas<'_> {
    /// The size of the drawing area.
    pub fn size(&self) -> Size {
        // SAFETY: the render target is a live COM object and the call only
        // reads from it.
        let size = unsafe { self.target.GetSize() };
        Size::new(size.width, size.height)
    }

    /// Replaces everything drawn so far with one colour.
    pub fn clear(&self, color: Color) {
        // SAFETY: a canvas only exists between BeginDraw and EndDraw, and
        // the colour outlives the call.
        unsafe { self.target.Clear(Some(&color.into())) };
    }

    /// Fills the area enclosed by a path that starts at `start`, follows
    /// `steps` and closes with a straight line back to `start`.
    pub fn fill_path(&self, start: Point, steps: &[Step], color: Color) -> Result<()> {
        let path = self.factory.closed_path(start, steps)?;
        // SAFETY: a canvas only exists between BeginDraw and EndDraw. The
        // colour, the path and the brush outlive the calls that use them.
        unsafe {
            let brush = self.target.CreateSolidColorBrush(&color.into(), None)?;
            self.target.FillGeometry(&path, &brush, None);
        }
        Ok(())
    }
}

/// Draws one frame on `target`.
///
/// The result is an error when drawing failed, also when Direct2D only says
/// so at the end of the frame, as it does when a window has to recreate its
/// render target.
pub fn draw<T>(
    factory: &Factory,
    target: &ID2D1RenderTarget,
    paint: impl FnOnce(&Canvas<'_>) -> Result<T>,
) -> Result<T> {
    // SAFETY: the render target is a live COM object, and the EndDraw that
    // has to follow comes right after painting.
    unsafe { target.BeginDraw() };
    let painted = paint(&Canvas { factory, target });
    // SAFETY: ends the frame begun above; the optional tags are not asked for.
    let ended = unsafe { target.EndDraw(None, None) };
    let value = painted?;
    ended?;
    Ok(value)
}
