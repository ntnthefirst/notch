//! What the bubble in the band of the open panel is filled with, and the
//! colour of an icon on it.

use super::Color;
use super::calendar::COLOURS;
use super::color::{SHELL, WHITE};
use crate::settings::appearance::Bubble;

/// The dot that stands for glass where the colours are chosen.
const GLASS_DOT: Color = Color::rgb(128, 132, 140);

/// A bubble of one colour: what fills it, and the icon on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filled {
    pub fill: Color,
    pub ink: Color,
}

/// How to fill a bubble. `None` is clear glass.
pub fn filled(bubble: Bubble) -> Option<Filled> {
    let fill = match bubble {
        Bubble::White => WHITE,
        Bubble::Blue => COLOURS[0],
        Bubble::Green => COLOURS[1],
        Bubble::Orange => COLOURS[2],
        Bubble::Purple => COLOURS[3],
        Bubble::Pink => COLOURS[4],
        Bubble::Glass => return None,
    };
    // Black stands out most on every one of these.
    Some(Filled { fill, ink: SHELL })
}

/// The dot that stands for it where the colours are chosen.
pub fn dot(bubble: Bubble) -> Color {
    filled(bubble).map_or(GLASS_DOT, |filled| filled.fill)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_stands_out_and_so_does_the_icon_on_it() {
        for bubble in Bubble::ALL {
            let Some(Filled { fill, ink }) = filled(*bubble) else {
                continue;
            };
            assert!(fill.contrast_on(SHELL) >= 4.5, "{bubble:?} on the shell");
            assert!(ink.contrast_on(fill) >= 4.5, "the icon on {bubble:?}");
        }
    }

    #[test]
    fn only_glass_is_not_filled() {
        for bubble in Bubble::ALL {
            assert_eq!(filled(*bubble).is_none(), *bubble == Bubble::Glass);
        }
    }
}
