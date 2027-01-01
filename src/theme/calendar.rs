//! The colours calendars are told apart by.

use super::{Color, Palette};

/// A calendar has one of these. The first is that of the user's own
/// events; a number past the last starts over. Each reads as a dot or a
/// slim bar on the shell and on a solid card.
pub const COLOURS: [Color; 8] = [
    Color::rgb(64, 156, 255),
    Color::rgb(50, 215, 75),
    Color::rgb(255, 159, 10),
    Color::rgb(191, 90, 242),
    Color::rgb(255, 55, 95),
    Color::rgb(100, 210, 255),
    Color::rgb(255, 214, 10),
    Color::rgb(172, 142, 104),
];

/// The same colours in the same order, each deep enough to show on white
/// and on light grey.
const COLOURS_ON_LIGHT: [Color; 8] = [
    Color::rgb(10, 104, 222),
    Color::rgb(26, 145, 62),
    Color::rgb(206, 98, 0),
    Color::rgb(150, 62, 206),
    Color::rgb(216, 24, 78),
    Color::rgb(0, 135, 180),
    Color::rgb(160, 122, 0),
    Color::rgb(138, 106, 66),
];

/// The colour of the calendar with this number, on the dark panel.
pub const fn colour(index: u8) -> Color {
    COLOURS[index as usize % COLOURS.len()]
}

/// The colour of the calendar with this number, on what `palette` draws.
pub fn colour_on(palette: &Palette, index: u8) -> Color {
    if palette.is_light() {
        COLOURS_ON_LIGHT[usize::from(index) % COLOURS_ON_LIGHT.len()]
    } else {
        colour(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::{DARK, LIGHT};

    /// What WCAG asks of a shape that tells things apart.
    const SHAPE: f32 = 3.0;

    #[test]
    fn every_colour_shows_on_the_shell_and_on_a_solid_card() {
        for set in [DARK, LIGHT] {
            for index in 0..COLOURS.len() as u8 {
                let colour = colour_on(&set, index);
                for ground in [set.shell, set.surface] {
                    assert!(colour.contrast_on(ground) >= SHAPE, "{colour:?}");
                }
            }
        }
    }

    #[test]
    fn a_number_past_the_last_starts_over() {
        assert_eq!(colour(0), COLOURS[0]);
        assert_eq!(colour(8), COLOURS[0]);
        assert_eq!(colour(255), COLOURS[255 % 8]);
    }
}
