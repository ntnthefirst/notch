//! What the bubble in the band of the open panel is filled with, and the
//! colour of an icon on it.

use super::Color;
use super::calendar::colour_of;
use super::color::{SHELL, WHITE};
use super::palette::INK;
use crate::settings::appearance::Bubble;

/// The dot that stands for glass where the colours are chosen.
const GLASS_DOT: Color = Color::rgb(128, 132, 140);

/// A bubble of one colour: what fills it, and the icon on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filled {
    pub fill: Color,
    pub ink: Color,
}

/// How to fill a bubble on a `light` panel or on a dark one. `None` is
/// clear glass.
pub fn filled(bubble: Bubble, light: bool) -> Option<Filled> {
    let of_calendar = |index| colour_of(light, index);
    let fill = match bubble {
        // What stands out most, so the other way round on a light panel.
        Bubble::White if light => INK,
        Bubble::White => WHITE,
        Bubble::Blue => of_calendar(0),
        Bubble::Green => of_calendar(1),
        Bubble::Orange => of_calendar(2),
        Bubble::Purple => of_calendar(3),
        Bubble::Pink => of_calendar(4),
        Bubble::Glass => return None,
    };
    // The colours for a light panel are deep, those for a dark one bright.
    let ink = if light { WHITE } else { SHELL };
    Some(Filled { fill, ink })
}

/// The dot that stands for it where the colours are chosen.
pub fn dot(bubble: Bubble, light: bool) -> Color {
    filled(bubble, light).map_or(GLASS_DOT, |filled| filled.fill)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::{DARK, LIGHT};

    #[test]
    fn every_colour_stands_out_and_so_does_the_icon_on_it() {
        // An icon is a shape; on black there is room for more.
        for (set, least) in [(DARK, 4.5), (LIGHT, 3.0)] {
            for bubble in Bubble::ALL {
                let Some(Filled { fill, ink }) = filled(*bubble, set.is_light()) else {
                    continue;
                };
                assert!(fill.contrast_on(set.shell) >= least, "{bubble:?} on it");
                assert!(ink.contrast_on(fill) >= least, "the icon on {bubble:?}");
            }
        }
    }

    #[test]
    fn only_glass_is_not_filled() {
        for bubble in Bubble::ALL {
            for light in [false, true] {
                assert_eq!(filled(*bubble, light).is_none(), *bubble == Bubble::Glass);
            }
        }
    }
}
