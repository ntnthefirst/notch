//! Light and texture: shapes filled or outlined with a gradient, and a
//! small tile repeated over a shape.

use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    D2D1_BITMAP_PROPERTIES, D2D1_BRUSH_PROPERTIES, D2D1_EXTEND_MODE_WRAP, ID2D1BitmapBrush,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::Result;

use super::painter::rounded;
use super::{Canvas, Figure, Paint, Painter};
use crate::geometry::{Rect, Subpath};
use crate::platform::bitmap::Pixels;

/// Resolution at which one pixel of the tile is one unit of its brush.
const BASE_DPI: f32 = 96.0;
const BYTES_PER_PIXEL: u32 = 4;

impl Painter<'_> {
    /// Fills `rect`, with corners of `radius`, with any paint.
    pub fn paint_rounded(&self, rect: Rect, radius: f32, paint: Paint<'_>) -> Result<()> {
        let brush = self.canvas().brush(paint)?;
        // SAFETY: a painter only exists during a frame; the rectangle and
        // the brush outlive the call.
        unsafe {
            self.target()
                .FillRoundedRectangle(&rounded(rect, radius), &brush);
        }
        Ok(())
    }

    /// Draws a line of `width` along the outline of `rect`, with corners
    /// of `radius`, with any paint. Half the line falls inside.
    pub fn trace_rounded(
        &self,
        rect: Rect,
        radius: f32,
        width: f32,
        paint: Paint<'_>,
    ) -> Result<()> {
        let brush = self.canvas().brush(paint)?;
        // SAFETY: as above. Without a stroke style the line is solid,
        // which is all a closed outline needs.
        unsafe {
            self.target()
                .DrawRoundedRectangle(&rounded(rect, radius), &brush, width, None);
        }
        Ok(())
    }
}

impl Canvas<'_> {
    /// Draws a line of `width` along a path that does not close, with any
    /// paint.
    pub fn trace(&self, path: Figure<'_>, width: f32, paint: Paint<'_>) -> Result<()> {
        let line = self.factory.path(&[Subpath {
            start: path.start,
            steps: path.steps,
            closed: false,
        }])?;
        let brush = self.brush(paint)?;
        // SAFETY: a canvas only exists between BeginDraw and EndDraw. The
        // path, the brush and the stroke style outlive the call.
        unsafe {
            self.target
                .DrawGeometry(&line, &brush, width, self.factory.round_stroke());
        }
        Ok(())
    }

    /// Lays `tile` over the area of `figure` again and again, each of its
    /// pixels on one pixel of this canvas.
    pub fn tile(&self, figure: Figure<'_>, tile: &Pixels) -> Result<()> {
        let shape = self.factory.closed_path(figure.start, figure.steps)?;
        let brush = self.tile_brush(tile)?;
        // SAFETY: a canvas only exists between BeginDraw and EndDraw. The
        // shape and the brush outlive the call.
        unsafe { self.target.FillGeometry(&shape, &brush, None) };
        Ok(())
    }

    fn tile_brush(&self, tile: &Pixels) -> Result<ID2D1BitmapBrush> {
        let size = D2D_SIZE_U {
            width: tile.width(),
            height: tile.height(),
        };
        let properties = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: BASE_DPI,
            dpiY: BASE_DPI,
        };
        let repeated = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_WRAP,
            extendModeY: D2D1_EXTEND_MODE_WRAP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        };
        let dips_per_pixel = 1.0 / self.scale();
        let placed = D2D1_BRUSH_PROPERTIES {
            opacity: 1.0,
            transform: Matrix3x2 {
                M11: dips_per_pixel,
                M22: dips_per_pixel,
                ..Matrix3x2::default()
            },
        };
        let bytes = tile.bytes();
        let pitch = tile.width() * BYTES_PER_PIXEL;
        // SAFETY: a canvas only exists between BeginDraw and EndDraw.
        // `Pixels` holds exactly `height` rows of `pitch` bytes in the
        // format named above, and Direct2D copies them before the call
        // returns. The properties outlive the calls that read them.
        unsafe {
            let bitmap =
                self.target
                    .CreateBitmap(size, Some(bytes.as_ptr().cast()), pitch, &properties)?;
            self.target
                .CreateBitmapBrush(&bitmap, Some(&repeated), Some(&placed))
        }
    }
}

// The pixels need an image in memory, which only the dev tooling has.
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests {
    use super::*;
    use crate::dev::offscreen::{Offscreen, Pixel};
    use crate::geometry::{Point, Size, Step};
    use crate::render::GradientStop;
    use crate::theme::color::WHITE;

    const SIDE: f32 = 40.0;

    fn falling() -> [GradientStop; 2] {
        [
            GradientStop {
                offset: 0.0,
                color: WHITE,
            },
            GradientStop {
                offset: 1.0,
                color: WHITE.alpha(0.0),
            },
        ]
    }

    #[test]
    fn a_gradient_fills_and_outlines_a_rounded_rectangle() {
        let offscreen = Offscreen::new().unwrap();
        let target = offscreen.target(Size::new(SIDE, 2.0 * SIDE), 1.0).unwrap();
        target
            .draw(|canvas| {
                let painter = Painter::new(canvas)?;
                let stops = falling();
                let down = |top: f32| Paint::Linear {
                    from: Point::new(0.0, top),
                    to: Point::new(0.0, top + SIDE),
                    stops: &stops,
                };
                painter.paint_rounded(Rect::new(0.0, 0.0, SIDE, SIDE), 10.0, down(0.0))?;
                let lower = Rect::new(1.0, SIDE + 1.0, SIDE - 2.0, SIDE - 2.0);
                painter.trace_rounded(lower, 0.0, 2.0, down(SIDE))
            })
            .unwrap();
        let pixels = target.pixels().unwrap();
        let opacity = |x, y| pixels.get(x, y).unwrap().a;
        assert!(opacity(20, 1) > 240);
        assert!((120..=135).contains(&opacity(20, 20)));
        assert!(opacity(20, 38) < 15);
        assert_eq!(pixels.get(0, 0), Some(Pixel::TRANSPARENT));
        // Of the outline only the line itself is drawn.
        assert!(opacity(20, 41) > 240);
        assert_eq!(opacity(20, 60), 0);
        assert!((120..=135).contains(&opacity(0, 60)));
    }

    #[test]
    fn a_tile_repeats_pixel_by_pixel_at_every_scale() {
        let tile = Pixels::new(2, 1, vec![255, 255, 255, 255, 0, 0, 0, 0]).unwrap();
        let steps = [
            Step::Line(Point::new(SIDE, 0.0)),
            Step::Line(Point::new(SIDE, SIDE)),
            Step::Line(Point::new(0.0, SIDE)),
        ];
        let whole = Figure {
            start: Point::new(0.0, 0.0),
            steps: &steps,
        };
        for scale in [1.0, 1.5, 2.0] {
            let offscreen = Offscreen::new().unwrap();
            let target = offscreen.target(Size::new(SIDE, SIDE), scale).unwrap();
            target.draw(|canvas| canvas.tile(whole, &tile)).unwrap();
            let pixels = target.pixels().unwrap();
            for x in 0..pixels.width() {
                let expected = if x % 2 == 0 { 255 } else { 0 };
                assert_eq!(pixels.get(x, 7).unwrap().a, expected, "{x} at {scale}");
            }
        }
    }

    #[test]
    fn an_open_path_is_not_closed_by_its_line() {
        let offscreen = Offscreen::new().unwrap();
        let target = offscreen.target(Size::new(SIDE, SIDE), 1.0).unwrap();
        let steps = [
            Step::Line(Point::new(5.0, 35.0)),
            Step::Line(Point::new(35.0, 35.0)),
            Step::Line(Point::new(35.0, 5.0)),
        ];
        let path = Figure {
            start: Point::new(5.0, 5.0),
            steps: &steps,
        };
        target
            .draw(|canvas| canvas.trace(path, 2.0, Paint::Solid(WHITE)))
            .unwrap();
        let pixels = target.pixels().unwrap();
        assert_eq!(pixels.get(5, 20).unwrap().a, 255);
        assert_eq!(pixels.get(20, 35).unwrap().a, 255);
        assert_eq!(pixels.get(20, 5).unwrap().a, 0);
        assert_eq!(pixels.get(20, 20).unwrap().a, 0);
    }
}
