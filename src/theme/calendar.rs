//! The colours calendars are told apart by.

use super::Color;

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

/// The colour of the calendar with this number.
pub const fn colour(index: u8) -> Color {
    COLOURS[index as usize % COLOURS.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::DARK;

    /// What WCAG asks of a shape that tells things apart.
    const SHAPE: f32 = 3.0;

    #[test]
    fn every_colour_shows_on_the_shell_and_on_a_solid_card() {
        for colour in COLOURS {
            for ground in [DARK.shell, DARK.surface] {
                assert!(colour.contrast_on(ground) >= SHAPE, "{colour:?}");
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
