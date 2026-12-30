//! The sheets on which the dev tooling sets drawings side by side.

use super::Color;

/// Free space around every picture on a sheet, in pixels.
pub const GAP: f32 = 16.0;

/// Side of the large picture of each drawing, in pixels.
pub const LARGE: f32 = 256.0;

/// The small sizes a drawing is judged at, each with the factor its pixels
/// are enlarged by so that every single one can be seen. The factors bring
/// all three to about the same size on the sheet.
pub const SMALL: [(u32, u32); 3] = [(16, 12), (24, 8), (32, 6)];

/// The icon sizes the logo sheet shows enlarged, each with its factor in
/// DIPs. The factors are even, so a pixel stays a whole number of pixels
/// at 150%.
pub const ENLARGED: [(u32, f32); 4] = [(16, 8.0), (20, 6.0), (24, 6.0), (32, 4.0)];

/// Width of one half of the logo sheet, in DIPs: the enlarged pictures of
/// [`ENLARGED`] in a row, with a [`GAP`] between them and around them.
pub const HALF_WIDTH: f32 = 600.0;

/// Height of the row on the logo sheet that shows the small icon sizes at
/// their true size, in DIPs. As high as the largest of them.
pub const STRIP: f32 = 64.0;

/// Height of a row of enlarged pictures on the logo sheet, in DIPs.
pub const ENLARGED_ROW: f32 = 144.0;

/// What a sheet of icons is laid out on: dark, as the panel is.
pub const BACKGROUND: Color = Color::rgb(18, 18, 20);
/// What the icons on a sheet are drawn in.
pub const SAMPLE: Color = Color::rgb(255, 255, 255);
/// The same, letting half of the sheet through: shapes of an icon that
/// overlap would show in it.
pub const SAMPLE_FAINT: Color = Color { a: 0.5, ..SAMPLE };
/// How many icons a sheet puts on a row.
pub const COLUMNS: usize = 10;

/// Side of the largest tile on the app icon sheet, in DIPs. Larger than
/// any tile of the panel, to compare the glyphs by eye.
pub const APP_TILE_LARGE: f32 = 64.0;
