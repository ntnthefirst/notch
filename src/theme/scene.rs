//! The stage on which the dev tooling draws its scenes.

use super::Color;

/// Free space around the subject of a scene, in DIPs. Even, so the subject
/// still starts on a whole pixel at 150%.
pub const MARGIN: f32 = 32.0;

/// Stands in for a wallpaper, so a black shell shows up in a saved image.
pub const BACKDROP: Color = Color::rgb(160, 166, 176);

/// The moments at which the scenes of the moving shell are taken, in
/// seconds after it set off: each about halfway through its movement.
pub const EMERGING_AT: f64 = 0.06;
pub const OPENING_AT: f64 = 0.12;
pub const CLOSING_AT: f64 = 0.1;

/// The wallpapers that the glass scenes are drawn over: the colours of
/// each, from the top of the image to the bottom.
pub const WALL_LIGHT: [Color; 2] = [Color::rgb(255, 255, 255), Color::rgb(226, 236, 248)];
pub const WALL_DARK: [Color; 2] = [Color::rgb(8, 10, 22), Color::rgb(28, 24, 52)];
/// The diagonal bands of the vivid one, and how wide each is in DIPs.
pub const WALL_VIVID: [Color; 5] = [
    Color::rgb(255, 0, 64),
    Color::rgb(255, 214, 0),
    Color::rgb(0, 200, 255),
    Color::rgb(120, 0, 255),
    Color::rgb(0, 220, 90),
];
pub const BAND: u32 = 96;
/// The busy one: a page of dark lines with a coloured tile here and there.
/// The height of a line and of the room it has, and the size of a tile.
pub const PAGE_LINE: u32 = 8;
pub const PAGE_PITCH: u32 = 18;
pub const PAGE_TILE: u32 = 72;
pub const PAGE_INK: Color = Color::rgb(40, 44, 52);

/// How far the blur of Windows reaches, about, in DIPs. Three passes of a
/// box of this half width come close to it.
pub const BLUR_REACH: usize = 12;
pub const BLUR_PASSES: usize = 3;
