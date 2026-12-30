//! Light around something: a colour that runs out to nothing on all sides.

use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D1_GRADIENT_STOP};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
};
use windows::core::Result;

use super::Painter;
use crate::geometry::Point;
use crate::theme::Color;

/// Colours between the middle and the edge of a glow. Light falls off
/// with the square of what is left of the way; a gradient runs straight
/// between two stops, and with this many the bends do not show.
const STOPS: usize = 6;

impl Painter<'_> {
    /// Lays a glow of `color` around `center`: as opaque as the colour is
    /// in the middle, and nothing at `radius`.
    pub fn glow(&self, center: Point, radius: f32, color: Color) -> Result<()> {
        if radius <= 0.0 || color.a <= 0.0 {
            return Ok(());
        }
        let stops: [D2D1_GRADIENT_STOP; STOPS] = std::array::from_fn(|index| {
            let along = index as f32 / (STOPS - 1) as f32;
            D2D1_GRADIENT_STOP {
                position: along,
                color: color.faded((1.0 - along) * (1.0 - along)).into(),
            }
        });
        let center: D2D_POINT_2F = center.into();
        let round = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center,
            gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
            radiusX: radius,
            radiusY: radius,
        };
        let area = D2D1_ELLIPSE {
            point: center,
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: a painter only exists during a frame. The stops, the
        // properties, the brush and the ellipse outlive the calls that
        // read them.
        unsafe {
            let stops = self.target().CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let brush = self
                .target()
                .CreateRadialGradientBrush(&round, None, &stops)?;
            self.target().FillEllipse(&area, &brush);
        }
        Ok(())
    }
}
