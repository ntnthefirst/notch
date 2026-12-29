//! The artwork of the logo, taken from `assets/logo/` when the app is built.

use crate::dev::svg::{self, Drawing, SvgError};

const COLOUR_MASTER: &str = include_str!("../../../assets/logo/notch.svg");
const MONO_MASTER: &str = include_str!("../../../assets/logo/notch-mono.svg");

/// The colour logo drawn again for each small size, on the pixels of that
/// size. Scaling the master down would smear its thin parts over half
/// pixels.
const COLOUR_GRID: [(u32, &str); 6] = [
    (16, include_str!("../../../assets/logo/grid/notch-16.svg")),
    (20, include_str!("../../../assets/logo/grid/notch-20.svg")),
    (24, include_str!("../../../assets/logo/grid/notch-24.svg")),
    (32, include_str!("../../../assets/logo/grid/notch-32.svg")),
    (40, include_str!("../../../assets/logo/grid/notch-40.svg")),
    (48, include_str!("../../../assets/logo/grid/notch-48.svg")),
];

/// The one-colour mark, drawn per size in the same way.
const MONO_GRID: [(u32, &str); 6] = [
    (16, include_str!("../../../assets/logo/grid/mono-16.svg")),
    (20, include_str!("../../../assets/logo/grid/mono-20.svg")),
    (24, include_str!("../../../assets/logo/grid/mono-24.svg")),
    (32, include_str!("../../../assets/logo/grid/mono-32.svg")),
    (40, include_str!("../../../assets/logo/grid/mono-40.svg")),
    (48, include_str!("../../../assets/logo/grid/mono-48.svg")),
];

/// The two versions of the logo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// The app icon: the mark in colour on its dark tile.
    Colour,
    /// The mark alone in one ink, for the tray.
    Mono,
}

impl Style {
    pub const ALL: [Self; 2] = [Self::Colour, Self::Mono];

    /// The drawing for a picture of `side` pixels: the one made for that
    /// size when there is one, otherwise the master.
    pub fn drawing(self, side: u32) -> Result<Drawing, SvgError> {
        svg::parse(self.source(side))
    }

    fn source(self, side: u32) -> &'static str {
        let (grid, master) = match self {
            Self::Colour => (&COLOUR_GRID, COLOUR_MASTER),
            Self::Mono => (&MONO_GRID, MONO_MASTER),
        };
        grid.iter()
            .find(|(size, _)| *size == side)
            .map_or(master, |(_, source)| source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_is_in_the_subset_the_reader_knows() {
        for style in Style::ALL {
            for side in [16, 20, 24, 32, 40, 48, 64] {
                assert!(style.drawing(side).is_ok(), "{style:?} at {side}");
            }
        }
    }

    #[test]
    fn a_grid_drawing_has_one_unit_per_pixel() {
        for style in Style::ALL {
            for side in [16_u32, 20, 24, 32, 40, 48] {
                let drawing = style.drawing(side).unwrap();
                assert_eq!(drawing.size.width, side as f32, "{style:?} at {side}");
                assert_eq!(drawing.size.height, side as f32, "{style:?} at {side}");
            }
        }
    }

    #[test]
    fn sizes_without_a_drawing_of_their_own_use_the_master() {
        for style in Style::ALL {
            assert_eq!(style.source(64), style.source(1024));
            assert_ne!(style.source(64), style.source(48));
        }
    }
}
