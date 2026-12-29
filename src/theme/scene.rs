//! The stage on which the dev tooling draws its scenes.

use super::Color;

/// Free space around the subject of a scene, in DIPs. Even, so the subject
/// still starts on a whole pixel at 150%.
pub const MARGIN: f32 = 32.0;

/// Stands in for a wallpaper, so a black shell shows up in a saved image.
pub const BACKDROP: Color = Color::rgb(160, 166, 176);
