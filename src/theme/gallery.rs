//! The sheets on which the dev tooling shows the UI kit, in DIPs.

use super::Color;
use super::palette::SystemColors;

/// Free space between the edge of a sheet and what is on it, and between
/// its columns.
pub const PAD: f32 = 24.0;

/// Height of the line that names the columns of a sheet.
pub const HEAD: f32 = 24.0;

/// The table of controls: the width of the names of its rows, and the
/// size of the cell each state of a control is shown in.
pub const NAME_WIDTH: f32 = 96.0;
pub const CELL_WIDTH: f32 = 124.0;
pub const CELL_HEIGHT: f32 = 44.0;

/// Width of a column on the sheets that are not a table.
pub const COLUMN: f32 = 280.0;

/// Height of the list, of a field of several lines, and of the place an
/// empty, loading or failed state is shown in.
pub const LIST: f32 = 364.0;
pub const NOTE: f32 = 68.0;
pub const STATE: f32 = 140.0;

/// The pictures on the sheets: the side of one, the room each takes with
/// its name under it, the side of a small one in a row, and the height of
/// the strip they stand in.
pub const TILE: f32 = 64.0;
pub const TILE_PITCH: f32 = 80.0;
pub const THUMB: f32 = 36.0;
pub const PICTURES: f32 = 84.0;

/// A sample picture is made this many pixels high: far larger than it is
/// shown, as artwork is.
pub const PICTURE_PX: u32 = 512;
/// What is on a sample picture: a sun in a sky from dusk to night, the
/// radius of the sun as a share of the height, and how far down it stands.
pub const COVER_DUSK: Color = Color::rgb(236, 112, 82);
pub const COVER_NIGHT: Color = Color::rgb(44, 30, 92);
pub const COVER_SUN: Color = Color::rgb(255, 214, 150);
pub const SUN_SHARE: f32 = 0.24;
pub const SUN_DROP: f32 = 0.6;

/// The widths that long words have to fit in on the sheet about trimming.
pub const NARROW: f32 = 132.0;

/// Seconds between the two frames a sheet is drawn in: long enough for
/// everything that moves to have arrived.
pub const SETTLED: f64 = 10.0;

/// How long before the second frame the things that are shown in motion
/// were set off.
pub const UNDER_WAY: f64 = 0.12;

/// A dark contrast theme, as Windows ships it under the name Night sky.
pub const NIGHT_SKY: SystemColors = SystemColors {
    window: Color::rgb(0, 0, 0),
    window_text: Color::rgb(255, 255, 255),
    hotlight: Color::rgb(128, 128, 255),
    gray_text: Color::rgb(166, 166, 166),
    highlight: Color::rgb(214, 180, 253),
    highlight_text: Color::rgb(43, 43, 43),
    button_face: Color::rgb(0, 0, 0),
    button_text: Color::rgb(255, 255, 255),
};

/// A light contrast theme, as Windows ships it under the name Desert.
pub const DESERT: SystemColors = SystemColors {
    window: Color::rgb(255, 250, 239),
    window_text: Color::rgb(61, 61, 61),
    hotlight: Color::rgb(28, 94, 117),
    gray_text: Color::rgb(103, 103, 103),
    highlight: Color::rgb(144, 57, 9),
    highlight_text: Color::rgb(255, 245, 227),
    button_face: Color::rgb(255, 250, 239),
    button_text: Color::rgb(32, 32, 32),
};
