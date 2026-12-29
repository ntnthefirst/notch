//! From the app's own geometry and colours to the Direct2D types.

use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D1_COLOR_F};

use crate::geometry::Point;
use crate::theme::Color;

impl From<Point> for D2D_POINT_2F {
    fn from(point: Point) -> Self {
        Self {
            x: point.x,
            y: point.y,
        }
    }
}

// Both sides keep alpha apart from the colour (straight alpha), so the
// components carry over unchanged.
impl From<Color> for D2D1_COLOR_F {
    fn from(color: Color) -> Self {
        Self {
            r: color.r,
            g: color.g,
            b: color.b,
            a: color.a,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_keep_their_coordinates() {
        let point = D2D_POINT_2F::from(Point::new(1.5, -2.0));
        assert_eq!((point.x, point.y), (1.5, -2.0));
    }

    #[test]
    fn colours_keep_their_components() {
        let color = D2D1_COLOR_F::from(Color::rgb(255, 0, 51));
        assert_eq!((color.r, color.g, color.b, color.a), (1.0, 0.0, 0.2, 1.0));
    }
}
