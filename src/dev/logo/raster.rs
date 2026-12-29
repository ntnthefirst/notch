//! Artwork as pixels, exactly as an icon file or a sheet will hold them.

use windows::core::Result;

use crate::dev::offscreen::{Offscreen, Pixel, Pixels, Target};
use crate::dev::svg::{Drawing, Frame};
use crate::geometry::{Point, Size, Step};
use crate::render::Canvas;
use crate::theme::Color;

/// Draws `drawing` on a transparent square of `side` pixels.
pub fn raster(offscreen: &Offscreen, drawing: &Drawing, side: u32, ink: Color) -> Result<Pixels> {
    target(offscreen, drawing, side, ink)?.pixels()
}

/// The same picture as a PNG file, kept in memory.
pub fn png(offscreen: &Offscreen, drawing: &Drawing, side: u32, ink: Color) -> Result<Vec<u8>> {
    target(offscreen, drawing, side, ink)?.png()
}

fn target<'a>(
    offscreen: &'a Offscreen,
    drawing: &Drawing,
    side: u32,
    ink: Color,
) -> Result<Target<'a>> {
    let side = side as f32;
    let target = offscreen.target(Size::new(side, side), 1.0)?;
    let frame = Frame::square(Point::new(0.0, 0.0), side);
    target.draw(|canvas| drawing.draw(canvas, frame, ink))?;
    Ok(target)
}

/// The pixels as an icon file stores them: row after row, top row first,
/// each pixel as blue, green, red and alpha, the colour not scaled by the
/// alpha.
pub fn straight_bgra(pixels: &Pixels) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(pixels.width() as usize * pixels.height() as usize * 4);
    for y in 0..pixels.height() {
        for x in 0..pixels.width() {
            let pixel = pixels.get(x, y).unwrap_or(Pixel::TRANSPARENT);
            let unscaled = |channel: u8| {
                let (channel, alpha) = (u32::from(channel), u32::from(pixel.a));
                // Rounded to the nearest whole value. Never above 255, as
                // a premultiplied channel is at most its alpha.
                (channel * 255 + alpha / 2).checked_div(alpha).unwrap_or(0) as u8
            };
            bytes.extend([
                unscaled(pixel.b),
                unscaled(pixel.g),
                unscaled(pixel.r),
                pixel.a,
            ]);
        }
    }
    bytes
}

/// Draws `pixels` with its top left corner at `origin`, every pixel as a
/// square of `zoom` canvas units: unsmoothed, so each one can be judged.
pub fn draw_pixels(canvas: &Canvas<'_>, pixels: &Pixels, origin: Point, zoom: f32) -> Result<()> {
    for y in 0..pixels.height() {
        for x in 0..pixels.width() {
            let Some(color) = pixels.get(x, y).and_then(straight) else {
                continue;
            };
            let left = origin.x + x as f32 * zoom;
            let top = origin.y + y as f32 * zoom;
            let (right, bottom) = (left + zoom, top + zoom);
            let square = [
                Step::Line(Point::new(right, top)),
                Step::Line(Point::new(right, bottom)),
                Step::Line(Point::new(left, bottom)),
            ];
            canvas.fill_path(Point::new(left, top), &square, color)?;
        }
    }
    Ok(())
}

/// The colour of a pixel with its alpha apart, or `None` when the pixel
/// shows nothing.
fn straight(pixel: Pixel) -> Option<Color> {
    if pixel.a == 0 {
        return None;
    }
    let alpha = f32::from(pixel.a);
    Some(Color {
        r: f32::from(pixel.r) / alpha,
        g: f32::from(pixel.g) / alpha,
        b: f32::from(pixel.b) / alpha,
        a: alpha / 255.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::svg::parse;

    const INK: Color = Color::rgb(255, 255, 255);

    fn quarter() -> Drawing {
        parse(r##"<svg viewBox="0 0 4 4"><path d="M0 0H2V2H0Z" fill="#336699"/></svg>"##).unwrap()
    }

    #[test]
    fn the_raster_has_the_asked_size_and_the_drawing_in_it() {
        let offscreen = Offscreen::new().unwrap();
        let pixels = raster(&offscreen, &quarter(), 8, INK).unwrap();
        assert_eq!((pixels.width(), pixels.height()), (8, 8));
        let inside = pixels.get(3, 3).unwrap();
        assert_eq!(
            (inside.r, inside.g, inside.b, inside.a),
            (0x33, 0x66, 0x99, 255)
        );
        assert_eq!(pixels.get(4, 4), Some(Pixel::TRANSPARENT));
    }

    #[test]
    fn the_png_has_the_asked_size() {
        let offscreen = Offscreen::new().unwrap();
        let file = png(&offscreen, &quarter(), 8, INK).unwrap();
        assert_eq!(&file[1..4], b"PNG");
        assert_eq!(&file[16..24], &[0, 0, 0, 8, 0, 0, 0, 8]);
    }

    #[test]
    fn stored_pixels_have_their_colour_apart_from_their_alpha() {
        let offscreen = Offscreen::new().unwrap();
        let half = parse(
            r##"<svg viewBox="0 0 2 1"><path d="M0 0H1V1H0Z" fill="#ff8000" fill-opacity="0.5"/></svg>"##,
        )
        .unwrap();
        let target = offscreen.target(Size::new(2.0, 1.0), 1.0).unwrap();
        let frame = Frame {
            origin: Point::new(0.0, 0.0),
            size: Size::new(2.0, 1.0),
        };
        target.draw(|canvas| half.draw(canvas, frame, INK)).unwrap();
        let bytes = straight_bgra(&target.pixels().unwrap());
        assert_eq!(bytes.len(), 8);
        let (blue, green, red, alpha) = (bytes[0], bytes[1], bytes[2], bytes[3]);
        assert!(alpha.abs_diff(128) <= 1, "alpha {alpha}");
        assert!(blue <= 2 && green.abs_diff(128) <= 2 && red >= 253);
        assert_eq!(&bytes[4..], &[0, 0, 0, 0]);
    }

    #[test]
    fn drawn_back_at_its_own_size_the_raster_is_unchanged() {
        let offscreen = Offscreen::new().unwrap();
        let original = raster(&offscreen, &quarter(), 8, INK).unwrap();
        let target = offscreen.target(Size::new(8.0, 8.0), 1.0).unwrap();
        target
            .draw(|canvas| draw_pixels(canvas, &original, Point::new(0.0, 0.0), 1.0))
            .unwrap();
        assert_eq!(target.pixels().unwrap(), original);
    }

    #[test]
    fn a_zoom_turns_every_pixel_into_a_square() {
        let offscreen = Offscreen::new().unwrap();
        let small = raster(&offscreen, &quarter(), 4, INK).unwrap();
        let target = offscreen.target(Size::new(12.0, 12.0), 1.0).unwrap();
        target
            .draw(|canvas| draw_pixels(canvas, &small, Point::new(0.0, 0.0), 3.0))
            .unwrap();
        let zoomed = target.pixels().unwrap();
        assert_eq!(zoomed.get(5, 5).unwrap().a, 255);
        assert_eq!(zoomed.get(6, 5), Some(Pixel::TRANSPARENT));
        assert_eq!(zoomed.get(5, 6), Some(Pixel::TRANSPARENT));
    }

    #[test]
    fn half_covered_pixels_keep_their_colour() {
        let pixel = Pixel {
            r: 64,
            g: 32,
            b: 0,
            a: 128,
        };
        let color = straight(pixel).unwrap();
        assert!((color.r - 0.5).abs() < 0.01 && (color.g - 0.25).abs() < 0.01);
        assert!((color.a - 0.502).abs() < 0.01);
        assert_eq!(straight(Pixel::TRANSPARENT), None);
    }
}
