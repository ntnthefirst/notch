//! Shapes made of several closed figures, filled with a colour or a gradient.

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_FILL_MODE_ALTERNATE, D2D1_FILL_MODE_WINDING, D2D1_GRADIENT_STOP,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, ID2D1Brush,
    ID2D1Geometry,
};
use windows::core::Result;

use super::Canvas;
use crate::geometry::{Point, Step};
use crate::theme::Color;

/// One closed outline: it starts at `start`, follows `steps` and closes
/// with a straight line back to `start`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure<'a> {
    pub start: Point,
    pub steps: &'a [Step],
}

/// Which of the areas that the figures of a shape enclose belong to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillRule {
    /// A figure cuts a hole only when it runs against the direction of the
    /// figure around it.
    NonZero,
    /// Every figure inside another one cuts a hole, whatever its direction.
    EvenOdd,
}

/// One colour at one place along a gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    /// From 0.0 at the start of the gradient to 1.0 at its end.
    pub offset: f32,
    pub color: Color,
}

/// What a shape is filled with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint<'a> {
    Solid(Color),
    /// Colours that change along the line from `from` to `to`.
    Linear {
        from: Point,
        to: Point,
        stops: &'a [GradientStop],
    },
}

impl Canvas<'_> {
    /// Fills the area that `figures` enclose together.
    pub fn fill_shape(
        &self,
        figures: &[Figure<'_>],
        rule: FillRule,
        paint: Paint<'_>,
    ) -> Result<()> {
        let mode = match rule {
            FillRule::NonZero => D2D1_FILL_MODE_WINDING,
            FillRule::EvenOdd => D2D1_FILL_MODE_ALTERNATE,
        };
        let mut parts: Vec<Option<ID2D1Geometry>> = Vec::with_capacity(figures.len());
        for figure in figures {
            let path = self.factory.closed_path(figure.start, figure.steps)?;
            parts.push(Some(path.into()));
        }
        // SAFETY: the factory is a live COM object and every part is a
        // closed geometry made by it.
        let shape = unsafe { self.factory.raw().CreateGeometryGroup(mode, &parts) }?;
        let brush = self.brush(paint)?;
        // SAFETY: a canvas only exists between BeginDraw and EndDraw. The
        // shape and the brush outlive the call.
        unsafe { self.target.FillGeometry(&shape, &brush, None) };
        Ok(())
    }

    pub(super) fn brush(&self, paint: Paint<'_>) -> Result<ID2D1Brush> {
        match paint {
            Paint::Solid(color) => {
                // SAFETY: the render target is a live COM object and the
                // colour outlives the call.
                let brush = unsafe { self.target.CreateSolidColorBrush(&color.into(), None) }?;
                Ok(brush.into())
            }
            Paint::Linear { from, to, stops } => {
                let stops: Vec<D2D1_GRADIENT_STOP> = stops
                    .iter()
                    .map(|stop| D2D1_GRADIENT_STOP {
                        position: stop.offset,
                        color: stop.color.into(),
                    })
                    .collect();
                let line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: from.into(),
                    endPoint: to.into(),
                };
                // SAFETY: the render target is a live COM object. The
                // stops, the line and the collection outlive the calls
                // that read them.
                let brush = unsafe {
                    let collection = self.target.CreateGradientStopCollection(
                        &stops,
                        D2D1_GAMMA_2_2,
                        D2D1_EXTEND_MODE_CLAMP,
                    )?;
                    self.target
                        .CreateLinearGradientBrush(&line, None, &collection)
                }?;
                Ok(brush.into())
            }
        }
    }
}
