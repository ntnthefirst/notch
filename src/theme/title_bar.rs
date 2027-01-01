//! The title bar the app draws for a window of its own, in DIPs: as high
//! and with buttons as large as those of Windows 11, in the same place.

use super::Color;
use super::kit::{SPACE, SPACE_WIDE};

pub const HEIGHT: f32 = 32.0;
pub const BUTTON: f32 = 46.0;
/// What the three of them take of the bar.
pub const BUTTONS: f32 = 3.0 * BUTTON;

/// The drawing on a button: its side, the line it is drawn with, and the
/// corners of the square that maximises. Behind the one that restores a
/// second square shows, this much further.
pub const GLYPH: f32 = 10.0;
pub const LINE: f32 = 1.0;
pub const CORNER: f32 = 1.5;
pub const BEHIND: f32 = 2.0;

/// The mark of the app and its name: how far from the side of the window,
/// how large, and how far apart.
pub const MARK_LEFT: f32 = SPACE_WIDE + SPACE;
pub const MARK: f32 = 16.0;
pub const MARK_GAP: f32 = SPACE;
/// The most of the bar a line of the name takes, however large the text.
pub const NAME_LINE: f32 = 24.0;

/// How far from the top the window is still resized by, and how far along
/// it from a side it is so in both directions. Less of it lies over the
/// buttons, which are there to be pressed.
pub const EDGE: f32 = 8.0;
pub const EDGE_OVER_BUTTONS: f32 = 3.0;
pub const EDGE_CORNER: f32 = 16.0;

/// The button that closes, under the pointer and held down, with what is
/// drawn on it: the red of Windows, in light and in dark.
pub const CLOSE: Color = Color::rgb(196, 43, 28);
pub const CLOSE_PRESSED: Color = Color::rgb(168, 36, 23);
pub const ON_CLOSE: Color = Color::rgb(255, 255, 255);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cross_shows_on_the_red() {
        for red in [CLOSE, CLOSE_PRESSED] {
            assert!(ON_CLOSE.contrast_on(red) >= 4.5);
        }
    }
}
