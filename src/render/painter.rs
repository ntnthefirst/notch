//! Plain shapes and text, drawn with one brush that is kept for the frame.
//!
//! A page draws hundreds of small things per frame. Direct2D has a direct
//! call for each of the shapes here, so none of them builds a path, and
//! the one brush only changes colour.

use std::cell::OnceCell;

use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_ROUND,
    D2D1_DASH_STYLE_SOLID, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE,
    D2D1_LINE_JOIN_ROUND, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES1,
    D2D1_STROKE_TRANSFORM_TYPE_NORMAL, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, ID2D1PathGeometry1, ID2D1RenderTarget,
    ID2D1SolidColorBrush, ID2D1StrokeStyle1,
};
use windows::core::Result;

use super::Canvas;
use super::text::Layout;
use crate::geometry::{Point, Rect};
use crate::theme::Color;
use crate::theme::color::WHITE;

/// Draws on a canvas for the length of one frame.
pub struct Painter<'a> {
    canvas: &'a Canvas<'a>,
    brush: ID2D1SolidColorBrush,
    /// Round ends for lines that are not closed. Made when first needed.
    round: OnceCell<ID2D1StrokeStyle1>,
}

impl<'a> Painter<'a> {
    pub fn new(canvas: &'a Canvas<'a>) -> Result<Self> {
        let target = canvas.target;
        // SAFETY: a canvas only exists between BeginDraw and EndDraw, and
        // the colour outlives the call. Text is smoothed in grey: the
        // surface is transparent, so the coloured fringes of ClearType
        // would be blended with whatever is behind the window.
        let brush = unsafe {
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            target.CreateSolidColorBrush(&WHITE.into(), None)
        }?;
        Ok(Self {
            canvas,
            brush,
            round: OnceCell::new(),
        })
    }

    /// The canvas, for drawing that has its own code, such as icons.
    pub fn canvas(&self) -> &'a Canvas<'a> {
        self.canvas
    }

    pub(super) fn target(&self) -> &'a ID2D1RenderTarget {
        self.canvas.target
    }

    /// The brush, in `color`.
    pub(super) fn brush(&self, color: Color) -> &ID2D1SolidColorBrush {
        // SAFETY: the brush is a live COM object and the colour outlives
        // the call.
        unsafe { self.brush.SetColor(&color.into()) };
        &self.brush
    }

    pub fn fill_rect(&self, rect: Rect, color: Color) {
        // SAFETY: a painter only exists during a frame; the rectangle
        // and the brush outlive the call.
        unsafe {
            self.target()
                .FillRectangle(&rect_f(rect), self.brush(color));
        }
    }

    /// Fills `rect` with corners of `radius`. A radius of half the height
    /// or more gives round ends.
    pub fn fill_rounded(&self, rect: Rect, radius: f32, color: Color) {
        // SAFETY: as in `fill_rect`.
        unsafe {
            self.target()
                .FillRoundedRectangle(&rounded(rect, radius), self.brush(color));
        }
    }

    /// Draws a line of `width` along the outline of `rect` with corners of
    /// `radius`. Half the line falls inside the rectangle and half outside.
    pub fn stroke_rounded(&self, rect: Rect, radius: f32, width: f32, color: Color) {
        // SAFETY: as in `fill_rect`. Without a stroke style the line is
        // solid, which is all a closed outline needs.
        unsafe {
            self.target().DrawRoundedRectangle(
                &rounded(rect, radius),
                self.brush(color),
                width,
                None,
            );
        }
    }

    pub fn fill_circle(&self, center: Point, radius: f32, color: Color) {
        // SAFETY: as in `fill_rect`.
        unsafe {
            self.target()
                .FillEllipse(&circle(center, radius), self.brush(color));
        }
    }

    /// Draws a circle of `radius` as a line of `width`.
    pub fn stroke_circle(&self, center: Point, radius: f32, width: f32, color: Color) {
        // SAFETY: as in `stroke_rounded`.
        unsafe {
            self.target()
                .DrawEllipse(&circle(center, radius), self.brush(color), width, None);
        }
    }

    /// Draws part of a circle as a line of `width` with round ends. It
    /// starts `from` turns past twelve o'clock and runs clockwise for
    /// `sweep` turns; a whole turn or more is the whole circle.
    pub fn arc(
        &self,
        center: Point,
        radius: f32,
        from: f32,
        sweep: f32,
        width: f32,
        color: Color,
    ) -> Result<()> {
        if sweep.is_nan() || sweep <= 0.0 {
            return Ok(());
        }
        if sweep >= 1.0 {
            self.stroke_circle(center, radius, width, color);
            return Ok(());
        }
        let path = self.arc_path(center, radius, from, sweep)?;
        let round = self.round_ends()?;
        // SAFETY: a painter only exists during a frame; the path, the
        // brush and the stroke style outlive the call.
        unsafe {
            self.target()
                .DrawGeometry(&path, self.brush(color), width, round);
        }
        Ok(())
    }

    fn arc_path(
        &self,
        center: Point,
        radius: f32,
        from: f32,
        sweep: f32,
    ) -> Result<ID2D1PathGeometry1> {
        let at = |turns: f32| {
            let (sin, cos) = (turns * std::f32::consts::TAU).sin_cos();
            Point::new(center.x + radius * sin, center.y - radius * cos)
        };
        let segment = D2D1_ARC_SEGMENT {
            point: at(from + sweep).into(),
            size: D2D_SIZE_F {
                width: radius,
                height: radius,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: if sweep > 0.5 {
                D2D1_ARC_SIZE_LARGE
            } else {
                D2D1_ARC_SIZE_SMALL
            },
        };
        // SAFETY: the factory is a live COM object. A new path is opened
        // once, here, and its sink gets the calls in the order Direct2D
        // asks: begin, segment, end, close. The segment outlives its call.
        unsafe {
            let path = self.canvas.factory.raw().CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(at(from).into(), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&segment);
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            Ok(path)
        }
    }

    fn round_ends(&self) -> Result<&ID2D1StrokeStyle1> {
        if let Some(style) = self.round.get() {
            return Ok(style);
        }
        let properties = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            // Only read for mitred corners, where it has to be at least one.
            miterLimit: 1.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
            transformType: D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
        };
        // SAFETY: the factory is a live COM object and the properties
        // outlive the call. A solid line takes no dash lengths.
        let style = unsafe {
            self.canvas
                .factory
                .raw()
                .CreateStrokeStyle(&properties, None)
        }?;
        Ok(self.round.get_or_init(|| style))
    }

    /// Draws a laid-out text with the top-left corner of its room at
    /// `origin`.
    pub fn text(&self, layout: &Layout, origin: Point, color: Color) {
        // SAFETY: a painter only exists during a frame; the layout and
        // the brush are live COM objects. Characters that carry their
        // own colours, as pictographs in a note do, keep them.
        unsafe {
            self.target().DrawTextLayout(
                origin.into(),
                layout.raw(),
                self.brush(color),
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
    }
}

pub(super) fn rect_f(rect: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: rect.left(),
        top: rect.top(),
        right: rect.right(),
        bottom: rect.bottom(),
    }
}

pub(super) fn rounded(rect: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    // Direct2D draws nothing sensible for a radius beyond half a side.
    let most = rect.width().min(rect.height()).max(0.0) / 2.0;
    let radius = radius.clamp(0.0, most);
    D2D1_ROUNDED_RECT {
        rect: rect_f(rect),
        radiusX: radius,
        radiusY: radius,
    }
}

fn circle(center: Point, radius: f32) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE {
        point: center.into(),
        radiusX: radius,
        radiusY: radius,
    }
}

// The pixels need an image in memory, which only the dev tooling has.
#[cfg(test)]
#[cfg(feature = "dev")]
mod tests;
