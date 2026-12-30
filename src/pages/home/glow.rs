//! The light of the artwork on the shell while music plays: one soft
//! glow in the colour the picture has as a whole.

use crate::geometry::Rect;
use crate::platform::bitmap::Pixels;
use crate::render::Result;
use crate::theme::Color;
use crate::theme::home::GLOW_SAMPLES;
use crate::ui::Ui;

const BYTES_PER_PIXEL: usize = 4;

/// The colour of `picture` as a whole. Colourful places count for more
/// than grey ones: the average of a whole picture is mud.
fn color_of(picture: &Pixels) -> Color {
    let (width, height) = (picture.width(), picture.height());
    let bytes = picture.bytes();
    let mut sum = [0.0_f32; 3];
    let mut weights = 0.0;
    for row in 0..GLOW_SAMPLES {
        for column in 0..GLOW_SAMPLES {
            // The middle of each of the cells the picture is divided in.
            let middle = |index: u32, side: u32| {
                (u64::from(2 * index + 1) * u64::from(side) / u64::from(2 * GLOW_SAMPLES)) as usize
            };
            let (x, y) = (middle(column, width), middle(row, height));
            let start = (y * width as usize + x) * BYTES_PER_PIXEL;
            let Some(pixel) = bytes.get(start..start + BYTES_PER_PIXEL) else {
                continue;
            };
            let [b, g, r] = [0, 1, 2].map(|at| f32::from(pixel[at]) / 255.0);
            let (high, low) = (r.max(g).max(b), r.min(g).min(b));
            let weight = high - low + f32::from(u8::from(high > 0.0)) * GREY_WEIGHT;
            for (sum, part) in sum.iter_mut().zip([r, g, b]) {
                *sum += part * weight;
            }
            weights += weight;
        }
    }
    if weights <= 0.0 {
        return Color::rgb(0, 0, 0);
    }
    let [r, g, b] = sum.map(|part| part / weights);
    Color { r, g, b, a: 1.0 }
}

/// What a grey place counts for beside a colourful one.
const GREY_WEIGHT: f32 = 0.1;

/// Lays the glow of `picture`, which stands in `art`, on the shell. It
/// reaches `radius` from the middle and is as strong as `level` says from
/// 0 to 1. The edges of `body` cut it off.
pub(in crate::pages) fn draw(
    ui: &Ui<'_>,
    body: Rect,
    art: Rect,
    picture: &Pixels,
    radius: f32,
    level: f32,
) -> Result<()> {
    let strength = ui.palette().glow * level.clamp(0.0, 1.0);
    if strength <= 0.0 {
        return Ok(());
    }
    let color = color_of(picture).alpha(strength);
    let painter = ui.painter();
    painter.clip(body, || painter.glow(art.center(), radius, color))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture whose pixel at each place is the colour `paint` gives, in
    /// red, green and blue.
    fn picture(side: u32, paint: impl Fn(u32, u32) -> [u8; 3]) -> Pixels {
        let mut bgra = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let [r, g, b] = paint(x, y);
                bgra.extend([b, g, r, u8::MAX]);
            }
        }
        Pixels::new(side, side, bgra).unwrap()
    }

    #[test]
    fn a_picture_of_one_colour_glows_in_that_colour() {
        let color = color_of(&picture(48, |_, _| [200, 100, 50]));
        assert!((color.r - 200.0 / 255.0).abs() < 1e-3);
        assert!((color.g - 100.0 / 255.0).abs() < 1e-3);
        assert!((color.b - 50.0 / 255.0).abs() < 1e-3);
    }

    #[test]
    fn a_grey_background_does_not_drown_the_colour_in_a_picture() {
        // One quarter red, the rest grey.
        let color = color_of(&picture(48, |x, y| {
            if x < 24 && y < 24 {
                [230, 30, 30]
            } else {
                [120, 120, 120]
            }
        }));
        assert!(color.r > 2.0 * color.g, "{color:?}");
    }

    #[test]
    fn a_black_or_a_tiny_picture_gives_a_colour_too() {
        assert_eq!(color_of(&picture(8, |_, _| [0; 3])), Color::rgb(0, 0, 0));
        let one = color_of(&picture(1, |_, _| [255, 255, 255]));
        assert_eq!((one.r, one.g, one.b), (1.0, 1.0, 1.0));
    }
}
