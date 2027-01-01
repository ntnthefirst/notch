//! Drawing that is cut off, faded out at its edges, made translucent as a
//! whole, or scaled.

use std::mem::ManuallyDrop;

use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_GRADIENT_STOP};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_GAMMA_2_2, D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, ID2D1Brush,
};
use windows::core::Result;

use super::Painter;
use super::painter::rect_f;
use crate::geometry::{Point, Rect};

const IDENTITY: Matrix3x2 = Matrix3x2 {
    M11: 1.0,
    M12: 0.0,
    M21: 0.0,
    M22: 1.0,
    M31: 0.0,
    M32: 0.0,
};

/// Along which sides content fades out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fade {
    /// At the top over the first length and at the bottom over the second,
    /// in DIPs. A length of zero leaves that side sharp.
    Vertical(f32, f32),
    /// At the left and at the right.
    Horizontal(f32, f32),
}

impl Fade {
    fn lengths(self) -> (f32, f32) {
        match self {
            Self::Vertical(start, end) | Self::Horizontal(start, end) => {
                (start.max(0.0), end.max(0.0))
            }
        }
    }
}

impl Painter<'_> {
    /// Draws what `paint` draws, cut off at the sides of `rect`.
    pub fn clip<T>(&self, rect: Rect, paint: impl FnOnce() -> Result<T>) -> Result<T> {
        // SAFETY: a painter only exists during a frame, and the rectangle
        // outlives the call. The cut follows the pixels it is given: a
        // caller that wants a sharp edge passes a rectangle on whole pixels.
        unsafe {
            self.target()
                .PushAxisAlignedClip(&rect_f(rect), D2D1_ANTIALIAS_MODE_ALIASED);
        }
        let painted = paint();
        // SAFETY: pops the clip pushed above; the two are always paired,
        // also when painting failed.
        unsafe { self.target().PopAxisAlignedClip() };
        painted
    }

    /// Draws what `paint` draws inside `rect`, fading to nothing towards
    /// the sides `fade` names. Unlike a gradient drawn on top, this works
    /// over glass: what is behind the content stays as it is.
    pub fn fade<T>(&self, rect: Rect, fade: Fade, paint: impl FnOnce() -> Result<T>) -> Result<T> {
        let (start, end) = fade.lengths();
        if start <= 0.0 && end <= 0.0 {
            return self.clip(rect, paint);
        }
        let mask = self.fade_mask(rect, fade)?;
        self.layer(rect, 1.0, Some(mask), paint)
    }

    /// Draws what `paint` draws inside `rect` as one whole that is
    /// `opacity` opaque, so shapes that overlap in it do not show through
    /// each other.
    pub fn translucent<T>(
        &self,
        rect: Rect,
        opacity: f32,
        paint: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        if opacity >= 1.0 {
            return paint();
        }
        self.layer(rect, opacity.max(0.0), None, paint)
    }

    /// Draws what `paint` draws, scaled by `factor` around `center`.
    pub fn scaled<T>(
        &self,
        center: Point,
        factor: f32,
        paint: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        if factor == 1.0 {
            return paint();
        }
        let mut before = IDENTITY;
        let scaled = Matrix3x2 {
            M11: factor,
            M22: factor,
            M31: center.x * (1.0 - factor),
            M32: center.y * (1.0 - factor),
            ..IDENTITY
        };
        // SAFETY: a painter only exists during a frame; `before` is valid
        // for the write and `scaled` outlives the call. A turn inside
        // it combines itself with this one.
        unsafe {
            self.target().GetTransform(&mut before);
            self.target().SetTransform(&scaled);
        }
        let painted = paint();
        // SAFETY: puts back the transform read above.
        unsafe { self.target().SetTransform(&before) };
        painted
    }

    /// Draws what `paint` draws, turned `turns` times round clockwise
    /// around `center`, on top of whatever scale there is.
    pub fn turned<T>(
        &self,
        center: Point,
        turns: f32,
        paint: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        if turns == 0.0 {
            return paint();
        }
        let mut before = IDENTITY;
        // SAFETY: a painter only exists during a frame, and `before` is
        // valid for the write.
        unsafe { self.target().GetTransform(&mut before) };
        let (sin, cos) = (turns * std::f32::consts::TAU).sin_cos();
        let (x, y) = (center.x, center.y);
        let (dx, dy) = (x - x * cos + y * sin, y - x * sin - y * cos);
        // First the turn, then what was there.
        let both = Matrix3x2 {
            M11: cos * before.M11 + sin * before.M21,
            M12: cos * before.M12 + sin * before.M22,
            M21: cos * before.M21 - sin * before.M11,
            M22: cos * before.M22 - sin * before.M12,
            M31: dx * before.M11 + dy * before.M21 + before.M31,
            M32: dx * before.M12 + dy * before.M22 + before.M32,
        };
        // SAFETY: `both` outlives the call.
        unsafe { self.target().SetTransform(&both) };
        let painted = paint();
        // SAFETY: puts back the transform read above.
        unsafe { self.target().SetTransform(&before) };
        painted
    }

    fn layer<T>(
        &self,
        rect: Rect,
        opacity: f32,
        mask: Option<ID2D1Brush>,
        paint: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        let mut parameters = D2D1_LAYER_PARAMETERS {
            contentBounds: rect_f(rect),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: IDENTITY,
            opacity,
            opacityBrush: ManuallyDrop::new(mask),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        // SAFETY: a painter only exists during a frame, and the parameters
        // outlive the call. Without a layer of its own, Direct2D provides
        // one.
        unsafe { self.target().PushLayer(&parameters, None) };
        let painted = paint();
        // SAFETY: pops the layer pushed above; the two are always paired,
        // also when painting failed.
        unsafe { self.target().PopLayer() };
        // SAFETY: the brush is not used after this and is dropped only here.
        unsafe { ManuallyDrop::drop(&mut parameters.opacityBrush) };
        painted
    }

    /// A brush that is opaque in the middle of `rect` and runs to nothing
    /// at the sides that fade.
    fn fade_mask(&self, rect: Rect, fade: Fade) -> Result<ID2D1Brush> {
        let (from, to, length) = match fade {
            Fade::Vertical(..) => (
                rect.origin,
                Point::new(rect.left(), rect.bottom()),
                rect.height(),
            ),
            Fade::Horizontal(..) => (
                rect.origin,
                Point::new(rect.right(), rect.top()),
                rect.width(),
            ),
        };
        let (start, end) = fade.lengths();
        let length = length.max(f32::MIN_POSITIVE);
        // The two fades never cross: each gets at most half the length.
        let start_at = (start / length).min(0.5);
        let end_at = 1.0 - (end / length).min(0.5);
        let stop = |position: f32, opacity: f32| D2D1_GRADIENT_STOP {
            position,
            color: D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: opacity,
            },
        };
        let stops = [
            stop(0.0, if start > 0.0 { 0.0 } else { 1.0 }),
            stop(start_at, 1.0),
            stop(end_at, 1.0),
            stop(1.0, if end > 0.0 { 0.0 } else { 1.0 }),
        ];
        let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: from.into(),
            endPoint: to.into(),
        };
        // SAFETY: a painter only exists during a frame; the stops and the
        // line outlive the calls that read them.
        let brush = unsafe {
            let stops = self.target().CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            self.target()
                .CreateLinearGradientBrush(&line, None, &stops)?
        };
        Ok(brush.into())
    }
}
