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
pub const LIST: f32 = 300.0;
pub const NOTE: f32 = 68.0;
pub const STATE: f32 = 140.0;

/// The widths that long words have to fit in on the sheet about trimming.
pub const NARROW: f32 = 132.0;

/// The marks that stand in for icons on the sheets: the length of their
/// arms and the thickness of their lines.
pub const MARK_ARM: f32 = 12.0;
pub const MARK_LINE: f32 = 1.5;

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
