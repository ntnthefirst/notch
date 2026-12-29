//! Arithmetic on pictures that needs no Windows: sizes, the way a camera
//! says which side is up, and putting see-through pixels on white.

/// How a picture has to be turned to stand upright, as cameras record it
/// in the orientation tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    /// Mirror left to right first.
    pub mirror: bool,
    /// Then this many quarter turns clockwise.
    pub quarters: u8,
}

impl Turn {
    pub const NONE: Self = Self {
        mirror: false,
        quarters: 0,
    };

    /// The turn for an orientation tag, which runs from 1 to 8. Anything
    /// else is taken as upright.
    pub const fn from_tag(tag: u16) -> Self {
        let (mirror, quarters) = match tag {
            2 => (true, 0),
            3 => (false, 2),
            4 => (true, 2),
            5 => (true, 3),
            6 => (false, 1),
            7 => (true, 1),
            8 => (false, 3),
            _ => (false, 0),
        };
        Self { mirror, quarters }
    }

    /// Whether width and height change places.
    pub const fn swaps_sides(self) -> bool {
        self.quarters % 2 == 1
    }

    /// The size of a picture after this turn.
    pub const fn apply(self, (width, height): (u32, u32)) -> (u32, u32) {
        if self.swaps_sides() {
            (height, width)
        } else {
            (width, height)
        }
    }
}

/// The size that fits inside `bounds` with the same proportions. A
/// picture that already fits keeps its size: nothing is ever enlarged.
pub fn fit((width, height): (u32, u32), (max_width, max_height): (u32, u32)) -> (u32, u32) {
    let fits = width <= max_width && height <= max_height;
    if fits || width == 0 || height == 0 {
        return (width, height);
    }
    // Compared as cross products, so no rounding decides which side
    // touches the bounds.
    let (w, h) = (u64::from(width), u64::from(height));
    let (max_w, max_h) = (u64::from(max_width), u64::from(max_height));
    let (fit_w, fit_h) = if w * max_h >= h * max_w {
        (max_w, (h * max_w + w / 2) / w)
    } else {
        ((w * max_h + h / 2) / h, max_h)
    };
    (fit_w.max(1) as u32, fit_h.max(1) as u32)
}

/// Puts pixels with transparency on a white background, for formats that
/// have none. Takes blue, green, red and alpha with the colours already
/// multiplied by alpha, and gives blue, green and red.
pub fn flatten_on_white(premultiplied: &[u8], flat: &mut Vec<u8>) {
    flat.clear();
    flat.reserve(premultiplied.len() / 4 * 3);
    for pixel in premultiplied.chunks_exact(4) {
        let white = u8::MAX - pixel[3];
        flat.extend(pixel[..3].iter().map(|colour| colour.saturating_add(white)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tags_one_to_eight_turn_a_picture() {
        for tag in [0, 1, 9, 274, u16::MAX] {
            assert_eq!(Turn::from_tag(tag), Turn::NONE, "{tag}");
        }
        for tag in 2..=8 {
            assert_ne!(Turn::from_tag(tag), Turn::NONE, "{tag}");
        }
    }

    #[test]
    fn a_quarter_turn_swaps_the_sides() {
        let swapping: Vec<u16> = (1..=8)
            .filter(|tag| Turn::from_tag(*tag).swaps_sides())
            .collect();
        assert_eq!(swapping, [5, 6, 7, 8]);
        assert_eq!(Turn::from_tag(6).apply((40, 30)), (30, 40));
        assert_eq!(Turn::from_tag(3).apply((40, 30)), (40, 30));
    }

    #[test]
    fn a_picture_that_fits_is_left_alone() {
        assert_eq!(fit((800, 600), (800, 600)), (800, 600));
        assert_eq!(fit((10, 20), (1_000, 1_000)), (10, 20));
        assert_eq!(fit((0, 20), (5, 5)), (0, 20));
    }

    #[test]
    fn a_larger_picture_shrinks_with_its_proportions() {
        assert_eq!(fit((4_000, 3_000), (1_000, 1_000)), (1_000, 750));
        assert_eq!(fit((3_000, 4_000), (1_000, 1_000)), (750, 1_000));
        assert_eq!(fit((4_000, 3_000), (2_000, 300)), (400, 300));
        assert_eq!(fit((1_001, 1_000), (1_000, 1_000)), (1_000, 999));
        // Never down to nothing, however thin.
        assert_eq!(fit((10_000, 1), (100, 100)), (100, 1));
        assert_eq!(fit((u32::MAX, u32::MAX), (7, 9)), (7, 7));
    }

    #[test]
    fn see_through_pixels_turn_white() {
        let mut flat = Vec::new();
        // Solid blue, fully see-through, and half see-through red.
        let pixels = [255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 128, 128];
        flatten_on_white(&pixels, &mut flat);
        assert_eq!(flat, [255, 0, 0, 255, 255, 255, 127, 127, 255]);

        flatten_on_white(&[], &mut flat);
        assert!(flat.is_empty());
    }
}
