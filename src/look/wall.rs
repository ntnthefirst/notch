//! Wallpapers made in code, and the same ones blurred, for the scenes of
//! the glass look. The blur stands in for that of Windows, which cannot be
//! drawn off screen; it shows how much of a backdrop gets through the
//! tint, not how the real one looks to the pixel.

use crate::platform::bitmap::Pixels;
use crate::theme::Color;
use crate::theme::scene::{
    BAND, BLUR_PASSES, BLUR_REACH, PAGE_INK, PAGE_LINE, PAGE_PITCH, PAGE_TILE, WALL_DARK,
    WALL_LIGHT, WALL_VIVID,
};

/// What the panel hangs over in a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    Light,
    Dark,
    /// A page full of text and pictures.
    Busy,
    /// Full colours, side by side.
    Vivid,
}

impl Wall {
    fn at(self, x: u32, y: u32, height: u32) -> Color {
        let down = y as f32 / height.max(1) as f32;
        match self {
            Self::Light => WALL_LIGHT[0].mix(WALL_LIGHT[1], down),
            Self::Dark => WALL_DARK[0].mix(WALL_DARK[1], down),
            Self::Vivid => WALL_VIVID[((x + y) / BAND) as usize % WALL_VIVID.len()],
            Self::Busy => page(x, y),
        }
    }

    /// The wallpaper as a picture of one pixel per DIP.
    pub fn picture(self, width: u32, height: u32) -> Option<Pixels> {
        let mut bytes = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let color = self.at(x, y, height);
                bytes.extend([byte(color.b), byte(color.g), byte(color.r), u8::MAX]);
            }
        }
        Pixels::new(width, height, bytes)
    }
}

fn byte(channel: f32) -> u8 {
    (channel.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Lines of uneven length, and every so often a tile in a full colour.
fn page(x: u32, y: u32) -> Color {
    let (column, tile) = (x / PAGE_TILE, y / PAGE_TILE);
    let mixed = column * 7 + tile * 13;
    if mixed % 5 == 0 {
        return WALL_VIVID[(mixed / 5) as usize % WALL_VIVID.len()];
    }
    let line = y / PAGE_PITCH;
    let word = (x + line * 37) % 61;
    if y % PAGE_PITCH < PAGE_LINE && word > 9 {
        PAGE_INK
    } else {
        WALL_LIGHT[0]
    }
}

/// The picture, blurred.
pub fn blurred(picture: &Pixels) -> Option<Pixels> {
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let mut bytes = picture.bytes().to_vec();
    for _ in 0..BLUR_PASSES {
        for row in 0..height {
            smooth(&mut bytes, row * width, 1, width);
        }
        for column in 0..width {
            smooth(&mut bytes, column, width, height);
        }
    }
    Pixels::new(picture.width(), picture.height(), bytes)
}

/// Replaces `count` pixels, the first at `start` and each `step` further,
/// by the average of their neighbours along that line.
fn smooth(bytes: &mut [u8], start: usize, step: usize, count: usize) {
    for channel in 0..4 {
        let place = |index: usize| (start + index * step) * 4 + channel;
        let line: Vec<u32> = (0..count)
            .map(|index| u32::from(bytes[place(index)]))
            .collect();
        for index in 0..count {
            let near = &line[index.saturating_sub(BLUR_REACH)..(index + BLUR_REACH + 1).min(count)];
            bytes[place(index)] = (near.iter().sum::<u32>() / near.len() as u32) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blur_keeps_an_even_colour_and_spreads_an_edge() {
        let mut bytes = Vec::new();
        for _ in 0..40 {
            for x in 0..80 {
                bytes.extend(if x < 40 { [0, 0, 0, 255] } else { [255; 4] });
            }
        }
        let soft = blurred(&Pixels::new(80, 40, bytes).unwrap()).unwrap();
        let red = |x: usize| soft.bytes()[(20 * 80 + x) * 4 + 2];
        assert_eq!((red(0), red(79)), (0, 255));
        assert!((100..=155).contains(&red(40)));
        assert!(soft.bytes().chunks_exact(4).all(|pixel| pixel[3] == 255));
    }
}
