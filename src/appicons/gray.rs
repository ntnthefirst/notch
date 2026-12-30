//! Turns the icon of an app into clean gray that shows on a dark tile.
//!
//! The colours go, the shape stays: every pixel keeps how much it covers.
//! The grays are spread out so that the lightest part of an icon comes out
//! white and the darkest part still stands off from the tile. Without
//! that, a dark icon on a dark tile would be a hole.

use crate::theme::appicons as tokens;

/// A picture: one pixel after another, top row first, each as blue, green,
/// red and alpha, the colour already scaled by the alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

impl Picture {
    /// A picture of these pixels, when there are exactly as many as the
    /// size asks for and the size is not nothing.
    pub fn new(width: u32, height: u32, bgra: Vec<u8>) -> Option<Self> {
        let bytes = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(BYTES_PER_PIXEL)?;
        (bytes > 0 && bgra.len() == bytes).then_some(Self {
            width,
            height,
            bgra,
        })
    }

    /// A picture of the pixels of an icon as the shell hands them out:
    /// see [`scale_if_straight`].
    pub fn from_icon(width: u32, height: u32, mut bgra: Vec<u8>) -> Option<Self> {
        scale_if_straight(&mut bgra);
        Self::new(width, height, bgra)
    }

    /// Whether any pixel shows anything.
    pub fn is_blank(&self) -> bool {
        self.bgra
            .chunks_exact(BYTES_PER_PIXEL)
            .all(|pixel| pixel[ALPHA] == 0)
    }
}

/// Scales the colours by the alpha when they are not yet, as in pictures
/// of icons as the shell hands them out.
///
/// The shell does not say whether the colours are scaled by the alpha
/// already. Icons mostly come with colours that are not. A colour above
/// its alpha cannot be a scaled one, so one such pixel shows that the
/// picture still has to be scaled, which is done here. A picture without
/// any such pixel is taken as it is: either way it is then right, or wrong
/// only by a shade in a few soft pixels.
pub fn scale_if_straight(bgra: &mut [u8]) {
    let scaled_by =
        |channel: u8, alpha: u8| ((u32::from(channel) * u32::from(alpha) + 127) / 255) as u8;
    let straight = bgra
        .chunks_exact(BYTES_PER_PIXEL)
        .any(|pixel| pixel[..ALPHA].iter().any(|channel| *channel > pixel[ALPHA]));
    if straight {
        for pixel in bgra.chunks_exact_mut(BYTES_PER_PIXEL) {
            let alpha = pixel[ALPHA];
            for channel in &mut pixel[..ALPHA] {
                *channel = scaled_by(*channel, alpha);
            }
        }
    }
}

const BYTES_PER_PIXEL: usize = 4;
const ALPHA: usize = 3;
/// The weights of red, green and blue in how light a colour looks (ITU-R
/// BT.709), in 256ths.
const RED_WEIGHT: u32 = 54;
const GREEN_WEIGHT: u32 = 183;
const BLUE_WEIGHT: u32 = 19;

/// Makes the picture gray, in place.
pub fn make_gray(picture: &mut Picture) {
    let mut seen = [0_u64; 256];
    for pixel in picture.bgra.chunks_exact(BYTES_PER_PIXEL) {
        if let Some(light) = lightness(pixel) {
            seen[usize::from(light)] += u64::from(pixel[ALPHA]);
        }
    }
    let Some((dark, light)) = range(&seen) else {
        return;
    };
    let grays = spread(dark, light);
    for pixel in picture.bgra.chunks_exact_mut(BYTES_PER_PIXEL) {
        let Some(light) = lightness(pixel) else {
            continue;
        };
        let alpha = u32::from(pixel[ALPHA]);
        let gray = u32::from(grays[usize::from(light)]);
        // Scaled by the alpha again, rounded to the nearest whole value.
        let scaled = ((gray * alpha + 127) / 255) as u8;
        pixel[0] = scaled;
        pixel[1] = scaled;
        pixel[2] = scaled;
    }
}

/// How light the colour of a pixel is, from 0 to 255, or `None` for a
/// pixel that shows nothing.
fn lightness(pixel: &[u8]) -> Option<u8> {
    let &[blue, green, red, alpha] = pixel else {
        return None;
    };
    if alpha == 0 {
        return None;
    }
    let alpha = u32::from(alpha);
    // The colour as it was before it was scaled by the alpha. A channel
    // above its alpha is not a valid pixel; it counts as fully on.
    let full = |channel: u8| ((u32::from(channel) * 255 + alpha / 2) / alpha).min(255);
    let weighed = full(red) * RED_WEIGHT + full(green) * GREEN_WEIGHT + full(blue) * BLUE_WEIGHT;
    Some((weighed >> 8) as u8)
}

/// The darkest and the lightest value of the picture, leaving out a small
/// share of stray pixels at both ends. `seen` holds how much of the picture
/// has each value. `None` for a picture that shows nothing.
fn range(seen: &[u64; 256]) -> Option<(u8, u8)> {
    let total: u64 = seen.iter().sum();
    if total == 0 {
        return None;
    }
    let clip = (total as f64 * f64::from(tokens::GRAY_CLIP)) as u64;
    let dark = first_past(seen.iter().enumerate(), clip)?;
    let light = first_past(seen.iter().enumerate().rev(), clip)?;
    Some((dark, light.max(dark)))
}

/// The first value at which more than `clip` of the picture has gone by.
fn first_past<'a>(values: impl Iterator<Item = (usize, &'a u64)>, clip: u64) -> Option<u8> {
    let mut passed = 0;
    values
        .map(|(value, amount)| {
            passed += amount;
            (value, passed)
        })
        .find(|(_, passed)| *passed > clip)
        .map(|(value, _)| value as u8)
}

/// The gray each value becomes, for a picture whose values run from `dark`
/// to `light`. The lightest part always ends at the ceiling. The darkest
/// part comes down to the floor only when the picture has enough contrast
/// of its own.
fn spread(dark: u8, light: u8) -> [u8; 256] {
    let (dark, light) = (f32::from(dark) / 255.0, f32::from(light) / 255.0);
    let own_range = (light - dark).max(tokens::GRAY_MIN_RANGE);
    let mut grays = [0_u8; 256];
    for (value, gray) in grays.iter_mut().enumerate() {
        let below_light = (light - value as f32 / 255.0).clamp(0.0, own_range);
        let share = 1.0 - below_light / own_range;
        let level = tokens::GRAY_FLOOR + share * (tokens::GRAY_CEILING - tokens::GRAY_FLOOR);
        *gray = (level.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    grays
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gray of the darkest part of a picture with full contrast.
    fn floor() -> u8 {
        (tokens::GRAY_FLOOR * 255.0).round() as u8
    }

    /// A picture one pixel high, from colours given as red, green, blue
    /// and alpha that is not scaled yet.
    fn picture(pixels: &[[u8; 4]]) -> Picture {
        let scaled =
            |channel: u8, alpha: u8| ((u32::from(channel) * u32::from(alpha) + 127) / 255) as u8;
        let bgra = pixels
            .iter()
            .flat_map(|&[r, g, b, a]| [scaled(b, a), scaled(g, a), scaled(r, a), a])
            .collect();
        Picture::new(pixels.len() as u32, 1, bgra).unwrap()
    }

    /// The gray and the alpha of every pixel after the conversion.
    fn grays(pixels: &[[u8; 4]]) -> Vec<(u8, u8)> {
        let mut picture = picture(pixels);
        make_gray(&mut picture);
        picture
            .bgra
            .chunks_exact(4)
            .map(|pixel| {
                assert_eq!(pixel[0], pixel[1]);
                assert_eq!(pixel[1], pixel[2]);
                (pixel[0], pixel[3])
            })
            .collect()
    }

    #[test]
    fn every_pixel_becomes_gray_and_keeps_its_alpha() {
        let out = grays(&[
            [255, 0, 0, 255],
            [0, 255, 0, 200],
            [0, 0, 255, 90],
            [12, 200, 90, 1],
            [0, 0, 0, 0],
        ]);
        let alphas: Vec<u8> = out.iter().map(|(_, alpha)| *alpha).collect();
        assert_eq!(alphas, [255, 200, 90, 1, 0]);
        // The colour stays scaled by the alpha: never above it.
        assert!(out.iter().all(|(gray, alpha)| gray <= alpha));
        assert_eq!(out[4], (0, 0));
    }

    #[test]
    fn colours_keep_their_order_of_lightness() {
        let out = grays(&[
            [0, 0, 255, 255],
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [255, 255, 255, 255],
        ]);
        let (blue, red, green, white) = (out[0].0, out[1].0, out[2].0, out[3].0);
        assert!(blue < red && red < green && green < white);
    }

    #[test]
    fn black_and_white_span_from_the_floor_to_the_ceiling() {
        let mut pixels = vec![[0, 0, 0, 255]; 50];
        pixels.extend(vec![[255, 255, 255, 255]; 50]);
        let out = grays(&pixels);
        assert_eq!(out[0].0, floor());
        assert_eq!(out[99].0, 255);
    }

    #[test]
    fn a_dark_icon_comes_out_light() {
        // One flat near-black shape, as many one-colour icons are.
        let out = grays(&[[10, 10, 12, 255]; 40]);
        assert!(out.iter().all(|(gray, _)| *gray == 255));
    }

    #[test]
    fn a_dark_icon_with_a_little_contrast_stays_well_above_the_tile() {
        let mut pixels = vec![[20, 20, 20, 255]; 50];
        pixels.extend(vec![[60, 60, 60, 255]; 50]);
        let out = grays(&pixels);
        assert_eq!(out[99].0, 255);
        // Its contrast grows, but not to the full range: the dark part
        // ends far above the floor.
        assert!(out[0].0 > floor() + 40 && out[0].0 < 255, "{}", out[0].0);
    }

    #[test]
    fn a_light_icon_keeps_its_light_parts_white() {
        let mut pixels = vec![[250, 250, 250, 255]; 50];
        pixels.extend(vec![[120, 160, 250, 255]; 50]);
        let out = grays(&pixels);
        assert_eq!(out[0].0, 255);
        assert!(out[99].0 < 255 && out[99].0 >= floor());
    }

    #[test]
    fn a_few_stray_pixels_do_not_set_the_range() {
        let mut pixels = vec![[30, 30, 30, 255]; 200];
        pixels.push([255, 255, 255, 255]);
        let out = grays(&pixels);
        // The one white pixel is left out: the dark shape still ends at
        // the ceiling.
        assert_eq!(out[0].0, 255);
        assert_eq!(out[200].0, 255);
    }

    #[test]
    fn half_covered_pixels_get_the_gray_of_their_colour() {
        let mut pixels = vec![[0, 0, 0, 255]; 50];
        pixels.extend(vec![[255, 255, 255, 255]; 50]);
        pixels.push([255, 255, 255, 128]);
        pixels.push([0, 0, 0, 128]);
        let out = grays(&pixels);
        assert_eq!(out[100], (128, 128));
        let floor_at_half = u32::from(floor()) * 128 / 255;
        assert!(u32::from(out[101].0).abs_diff(floor_at_half) <= 1);
    }

    #[test]
    fn a_picture_that_shows_nothing_stays_as_it_is() {
        let mut blank = picture(&[[0, 0, 0, 0]; 6]);
        assert!(blank.is_blank());
        let before = blank.clone();
        make_gray(&mut blank);
        assert_eq!(blank, before);
        assert!(!picture(&[[0, 0, 0, 0], [9, 9, 9, 1]]).is_blank());
    }

    #[test]
    fn pixels_that_are_not_valid_do_not_overflow() {
        // Colour above alpha, as a careless program may write it.
        let mut odd = Picture::new(1, 1, vec![255, 255, 255, 3]).unwrap();
        make_gray(&mut odd);
        assert_eq!(odd.bgra, [3, 3, 3, 3]);
    }

    #[test]
    fn an_icon_with_unscaled_colours_is_scaled_by_its_alpha() {
        // Yellow at full, at half and at no strength, colours unscaled.
        let pixels = vec![0, 200, 250, 255, 0, 200, 250, 128, 0, 200, 250, 0];
        let icon = Picture::from_icon(3, 1, pixels).unwrap();
        assert_eq!(icon.bgra, [0, 200, 250, 255, 0, 100, 125, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn an_icon_with_scaled_colours_stays_as_it_is() {
        let pixels = vec![0, 200, 250, 255, 0, 100, 125, 128, 0, 0, 0, 0];
        let icon = Picture::from_icon(3, 1, pixels.clone()).unwrap();
        assert_eq!(icon.bgra, pixels);
        assert!(Picture::from_icon(3, 1, vec![0; 11]).is_none());
    }

    #[test]
    fn a_picture_needs_exactly_its_pixels() {
        assert!(Picture::new(2, 2, vec![0; 16]).is_some());
        assert!(Picture::new(2, 2, vec![0; 15]).is_none());
        assert!(Picture::new(0, 2, Vec::new()).is_none());
        assert!(Picture::new(u32::MAX, u32::MAX, Vec::new()).is_none());
    }
}
