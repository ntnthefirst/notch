//! Lines along a path on a canvas, and drawing calls that land as one
//! group with a single opacity and a mask.

use std::mem::ManuallyDrop;

use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS,
    ID2D1Geometry,
};
use windows::core::Result;

use super::{Canvas, Figure};
use crate::geometry::{Rect, Subpath};
use crate::theme::Color;

/// Resolution at which one DIP is one pixel.
const BASE_DPI: f32 = 96.0;

const IDENTITY: Matrix3x2 = Matrix3x2 {
    M11: 1.0,
    M12: 0.0,
    M21: 0.0,
    M22: 1.0,
    M31: 0.0,
    M32: 0.0,
};

/// How a group of drawing calls lands on the canvas.
#[derive(Clone, Copy, Debug)]
pub struct Group<'a> {
    /// Nothing of the group shows outside this rectangle.
    pub bounds: Rect,
    /// Applied once to the finished group, so shapes that overlap inside it
    /// do not show through each other.
    pub opacity: f32,
    /// When given, the group only shows inside these figures. A figure
    /// inside another one is a hole.
    pub mask: Option<&'a [Figure<'a>]>,
}

impl Canvas<'_> {
    /// Pixels per DIP on this canvas.
    pub fn scale(&self) -> f32 {
        let (mut horizontal, mut vertical) = (BASE_DPI, BASE_DPI);
        // SAFETY: the render target is a live COM object and both pointers
        // are valid for the write.
        unsafe { self.target.GetDpi(&mut horizontal, &mut vertical) };
        horizontal / BASE_DPI
    }

    /// Draws a line of `width` DIPs along every part of a path, with round
    /// ends and round corners. The parts are stroked as one shape: where
    /// they cross, the colour is laid down once.
    pub fn stroke_path(&self, path: &[Subpath<'_>], width: f32, color: Color) -> Result<()> {
        let path = self.factory.path(path)?;
        // SAFETY: a canvas only exists between BeginDraw and EndDraw. The
        // colour, the path, the brush and the stroke style outlive the
        // calls that use them.
        unsafe {
            let brush = self.target.CreateSolidColorBrush(&color.into(), None)?;
            self.target
                .DrawGeometry(&path, &brush, width, self.factory.round_stroke());
        }
        Ok(())
    }

    /// Draws everything `paint` draws as one group: see [`Group`].
    pub fn group<T>(&self, group: &Group<'_>, paint: impl FnOnce() -> Result<T>) -> Result<T> {
        let mask = match group.mask {
            Some(figures) => Some(self.mask(figures)?),
            None => None,
        };
        let right = group.bounds.origin.x + group.bounds.size.width;
        let bottom = group.bounds.origin.y + group.bounds.size.height;
        let mut parameters = D2D1_LAYER_PARAMETERS {
            contentBounds: D2D_RECT_F {
                left: group.bounds.origin.x,
                top: group.bounds.origin.y,
                right,
                bottom,
            },
            geometricMask: ManuallyDrop::new(mask),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: IDENTITY,
            opacity: group.opacity,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        // SAFETY: a canvas only exists between BeginDraw and EndDraw, and
        // the parameters outlive the call. Without a layer of its own,
        // Direct2D provides one.
        unsafe { self.target.PushLayer(&parameters, None) };
        let painted = paint();
        // SAFETY: pops the layer pushed above; the calls are always paired,
        // also when painting failed.
        unsafe { self.target.PopLayer() };
        // SAFETY: the mask is not used after this and is dropped only here.
        unsafe { ManuallyDrop::drop(&mut parameters.geometricMask) };
        painted
    }

    /// The area that `figures` enclose together, holes left out.
    fn mask(&self, figures: &[Figure<'_>]) -> Result<ID2D1Geometry> {
        let outlines: Vec<Subpath<'_>> = figures
            .iter()
            .map(|figure| Subpath {
                start: figure.start,
                steps: figure.steps,
                closed: true,
            })
            .collect();
        Ok(self.factory.path(&outlines)?.into())
    }
}

// Drawing needs the off-screen renderer of the dev build.
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests {
    use super::*;
    use crate::dev::offscreen::{Offscreen, Pixels};
    use crate::geometry::{Point, Size, Step};
    use crate::render::{FillRule, Paint};

    const WHITE: Color = Color::rgb(255, 255, 255);

    /// The other three corners of a square that starts at `left`, `top`.
    fn sides(left: f32, top: f32, side: f32) -> [Step; 3] {
        [
            Step::Line(Point::new(left + side, top)),
            Step::Line(Point::new(left + side, top + side)),
            Step::Line(Point::new(left, top + side)),
        ]
    }

    fn square(left: f32, top: f32, steps: &[Step]) -> Figure<'_> {
        Figure {
            start: Point::new(left, top),
            steps,
        }
    }

    fn fill(canvas: &Canvas<'_>, figures: &[Figure<'_>]) -> Result<()> {
        canvas.fill_shape(figures, FillRule::EvenOdd, Paint::Solid(WHITE))
    }

    /// A canvas of 20 by 20 pixels after `paint` drew on it.
    fn drawn(paint: impl FnOnce(&Canvas<'_>) -> Result<()>) -> Pixels {
        let offscreen = Offscreen::new().unwrap();
        let target = offscreen.target(Size::new(20.0, 20.0), 1.0).unwrap();
        target.draw(paint).unwrap();
        target.pixels().unwrap()
    }

    fn alpha(pixels: &Pixels, x: u32, y: u32) -> u8 {
        pixels.get(x, y).unwrap().a
    }

    #[test]
    fn the_scale_is_that_of_the_target() {
        let offscreen = Offscreen::new().unwrap();
        for scale in [1.0, 1.5, 3.0] {
            let target = offscreen.target(Size::new(8.0, 8.0), scale).unwrap();
            assert_eq!(target.draw(|canvas| Ok(canvas.scale())).unwrap(), scale);
        }
    }

    #[test]
    fn lines_that_cross_are_laid_down_once() {
        let (across, down) = (
            [Step::Line(Point::new(18.0, 10.0))],
            [Step::Line(Point::new(10.0, 18.0))],
        );
        let open = |x: f32, y: f32, steps| Subpath {
            start: Point::new(x, y),
            steps,
            closed: false,
        };
        let subpaths = [open(2.0, 10.0, &across), open(10.0, 2.0, &down)];
        let faint = Color { a: 0.5, ..WHITE };
        let pixels = drawn(|canvas| canvas.stroke_path(&subpaths, 4.0, faint));
        // Half of 255 on a line and where the two cross alike.
        assert_eq!(alpha(&pixels, 5, 10), alpha(&pixels, 10, 10));
        assert!(alpha(&pixels, 10, 10).abs_diff(128) <= 1);
        // A line that ends is round: its end reaches past the last point.
        assert!(alpha(&pixels, 19, 10) > 0);
        assert_eq!(alpha(&pixels, 19, 12), 0);
    }

    #[test]
    fn a_group_gets_its_opacity_once_and_shows_only_inside_its_mask() {
        let (first, second, window, hole) = (
            sides(2.0, 2.0, 10.0),
            sides(8.0, 8.0, 10.0),
            sides(0.0, 0.0, 14.0),
            sides(5.0, 5.0, 2.0),
        );
        let mask = [square(0.0, 0.0, &window), square(5.0, 5.0, &hole)];
        let group = Group {
            bounds: Rect::new(0.0, 0.0, 20.0, 20.0),
            opacity: 0.5,
            mask: Some(&mask),
        };
        let pixels = drawn(|canvas| {
            canvas.group(&group, || {
                fill(canvas, &[square(2.0, 2.0, &first)])?;
                fill(canvas, &[square(8.0, 8.0, &second)])
            })
        });
        // Where the two squares overlap the group is no denser than elsewhere.
        assert_eq!(alpha(&pixels, 4, 4), alpha(&pixels, 10, 10));
        assert!(alpha(&pixels, 10, 10).abs_diff(128) <= 1);
        // The second square is cut off where the mask ends, and nothing
        // shows in the hole of the mask.
        assert!(alpha(&pixels, 12, 12) > 0);
        assert_eq!(alpha(&pixels, 16, 16), 0);
        assert_eq!(alpha(&pixels, 5, 5), 0);
    }

    #[test]
    fn a_group_passes_on_what_painting_returns() {
        let group = Group {
            bounds: Rect::new(0.0, 0.0, 20.0, 20.0),
            opacity: 1.0,
            mask: None,
        };
        let offscreen = Offscreen::new().unwrap();
        let target = offscreen.target(Size::new(20.0, 20.0), 1.0).unwrap();
        let answer = target
            .draw(|canvas| canvas.group(&group, || Ok(7)))
            .unwrap();
        assert_eq!(answer, 7);
    }
}
