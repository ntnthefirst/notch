//! Draws a [`Drawing`] on a canvas.

use super::{Drawing, Fill, Shape};
use crate::geometry::{Point, Size, Step};
use crate::render::{Canvas, Figure, GradientStop, Paint, Result};
use crate::theme::Color;

/// Where on a canvas a drawing goes. The drawing is stretched to fill it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub origin: Point,
    pub size: Size,
}

impl Frame {
    /// A square frame.
    pub const fn square(origin: Point, side: f32) -> Self {
        Self {
            origin,
            size: Size::new(side, side),
        }
    }
}

/// Maps the coordinates of a drawing to those of the canvas.
struct Map {
    from: Point,
    to: Point,
    scale_x: f32,
    scale_y: f32,
}

impl Map {
    fn point(&self, point: Point) -> Point {
        Point::new(
            self.to.x + (point.x - self.from.x) * self.scale_x,
            self.to.y + (point.y - self.from.y) * self.scale_y,
        )
    }

    fn step(&self, step: &Step) -> Step {
        match *step {
            Step::Line(end) => Step::Line(self.point(end)),
            Step::Curve(first, second, end) => {
                Step::Curve(self.point(first), self.point(second), self.point(end))
            }
        }
    }
}

impl Drawing {
    /// Draws the drawing in `frame`. Shapes filled with `currentColor` get
    /// the colour `ink`.
    pub fn draw(&self, canvas: &Canvas<'_>, frame: Frame, ink: Color) -> Result<()> {
        let map = Map {
            from: self.origin,
            to: frame.origin,
            scale_x: frame.size.width / self.size.width,
            scale_y: frame.size.height / self.size.height,
        };
        for shape in &self.shapes {
            draw_shape(canvas, shape, &map, ink)?;
        }
        Ok(())
    }
}

fn draw_shape(canvas: &Canvas<'_>, shape: &Shape, map: &Map, ink: Color) -> Result<()> {
    let placed: Vec<(Point, Vec<Step>)> = shape
        .outlines
        .iter()
        .map(|outline| {
            let steps = outline.steps.iter().map(|step| map.step(step)).collect();
            (map.point(outline.start), steps)
        })
        .collect();
    let figures: Vec<Figure<'_>> = placed
        .iter()
        .map(|(start, steps)| Figure {
            start: *start,
            steps,
        })
        .collect();
    let faded = |color: Color| Color {
        a: color.a * shape.opacity,
        ..color
    };
    match &shape.fill {
        Fill::Solid(color) => canvas.fill_shape(&figures, shape.rule, Paint::Solid(faded(*color))),
        Fill::Ink => canvas.fill_shape(&figures, shape.rule, Paint::Solid(faded(ink))),
        Fill::Linear(gradient) => {
            let stops: Vec<GradientStop> = gradient
                .stops
                .iter()
                .map(|stop| GradientStop {
                    offset: stop.offset,
                    color: faded(stop.color),
                })
                .collect();
            let paint = Paint::Linear {
                from: map.point(gradient.from),
                to: map.point(gradient.to),
                stops: &stops,
            };
            canvas.fill_shape(&figures, shape.rule, paint)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::offscreen::{Offscreen, Pixel};
    use crate::dev::svg::parse;

    const WHITE: Color = Color::rgb(255, 255, 255);

    /// Draws an SVG file on a transparent image of `side` pixels and gives
    /// the pixel at `x`, `y`.
    fn pixel_of(text: &str, side: u32, x: u32, y: u32) -> Pixel {
        let drawing = parse(text).unwrap();
        let offscreen = Offscreen::new().unwrap();
        let target = offscreen
            .target(Size::new(side as f32, side as f32), 1.0)
            .unwrap();
        let frame = Frame::square(Point::new(0.0, 0.0), side as f32);
        target
            .draw(|canvas| drawing.draw(canvas, frame, WHITE))
            .unwrap();
        target.pixels().unwrap().get(x, y).unwrap()
    }

    fn svg(body: &str) -> String {
        format!(r#"<svg viewBox="0 0 8 8">{body}</svg>"#)
    }

    #[test]
    fn a_shape_lands_on_whole_pixels_at_its_own_size() {
        let text = svg(r##"<path d="M2 2H6V6H2Z" fill="#ff0000"/>"##);
        let red = Pixel {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        assert_eq!(pixel_of(&text, 8, 2, 2), red);
        assert_eq!(pixel_of(&text, 8, 5, 5), red);
        assert_eq!(pixel_of(&text, 8, 1, 2), Pixel::TRANSPARENT);
        assert_eq!(pixel_of(&text, 8, 6, 5), Pixel::TRANSPARENT);
    }

    #[test]
    fn the_drawing_scales_to_its_frame() {
        let text = svg(r##"<path d="M2 2H6V6H2Z" fill="#ff0000"/>"##);
        assert_eq!(pixel_of(&text, 32, 7, 7), Pixel::TRANSPARENT);
        assert_eq!(pixel_of(&text, 32, 8, 8).a, 255);
        assert_eq!(pixel_of(&text, 32, 23, 23).a, 255);
        assert_eq!(pixel_of(&text, 32, 24, 24), Pixel::TRANSPARENT);
    }

    #[test]
    fn an_inner_outline_cuts_a_hole_under_the_even_odd_rule_only() {
        let d = "M0 0H8V8H0Z M2 2H6V6H2Z";
        let holed = svg(&format!(
            r##"<path d="{d}" fill="#000" fill-rule="evenodd"/>"##
        ));
        let solid = svg(&format!(r##"<path d="{d}" fill="#000"/>"##));
        assert_eq!(pixel_of(&holed, 8, 4, 4), Pixel::TRANSPARENT);
        assert_eq!(pixel_of(&holed, 8, 1, 1), Pixel::BLACK);
        assert_eq!(pixel_of(&solid, 8, 4, 4), Pixel::BLACK);
    }

    #[test]
    fn an_outline_against_the_direction_cuts_a_hole_under_the_default_rule() {
        let text = svg(r##"<path d="M0 0H8V8H0Z M2 2V6H6V2Z" fill="#000"/>"##);
        assert_eq!(pixel_of(&text, 8, 4, 4), Pixel::TRANSPARENT);
        assert_eq!(pixel_of(&text, 8, 7, 7), Pixel::BLACK);
    }

    #[test]
    fn current_colour_takes_the_ink() {
        let text = svg(r#"<path d="M0 0H8V8H0Z" fill="currentColor"/>"#);
        let pixel = pixel_of(&text, 8, 4, 4);
        assert_eq!((pixel.r, pixel.g, pixel.b, pixel.a), (255, 255, 255, 255));
    }

    #[test]
    fn the_opacity_thins_the_fill() {
        let text = svg(r##"<path d="M0 0H8V8H0Z" fill="#fff" fill-opacity="0.5"/>"##);
        let pixel = pixel_of(&text, 8, 4, 4);
        assert!((126..=129).contains(&pixel.a), "{pixel:?}");
        // Premultiplied: the colour is scaled with the alpha.
        assert_eq!(pixel.r, pixel.a);
    }

    #[test]
    fn a_gradient_runs_from_its_first_colour_to_its_last() {
        let text = svg(r##"<defs>
              <linearGradient id="g" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="8">
                <stop offset="0" stop-color="#ffffff"/>
                <stop offset="1" stop-color="#000000"/>
              </linearGradient>
            </defs>
            <path d="M0 0H8V8H0Z" fill="url(#g)"/>"##);
        let top = pixel_of(&text, 8, 4, 0);
        let bottom = pixel_of(&text, 8, 4, 7);
        assert!(top.r > 220 && bottom.r < 35, "{top:?} {bottom:?}");
        assert_eq!((top.a, bottom.a), (255, 255));
    }
}
