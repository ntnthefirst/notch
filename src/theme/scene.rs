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
