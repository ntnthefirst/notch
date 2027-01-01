//! Light glass: the same material with daylight in it. It is for whoever
//! has apps look light, and takes the same test as the dark one: whatever
//! lies behind it, every pair of text and surface keeps 4.5 to 1.

use super::Glaze;
use crate::theme::Color;
use crate::theme::color::{SHELL, WHITE};
use crate::theme::palette::{INK, LIGHT, Palette};

/// Light comes from above here as well. On something this bright it is the
/// shadow below that shows a surface, so the lower edge is the strong one.
pub const GLAZE: Glaze = Glaze {
    tint: Color::rgb(246, 245, 243).alpha(0.88),
    edge_tint: Color::rgb(248, 247, 245).alpha(0.92),
    // The line around the whole shell does this work.
    rim: INK.alpha(0.0),
    sheen: WHITE.alpha(0.04),
    shade: SHELL.alpha(0.02),
    rim_steps: [0.9, 0.9, 1.7],
    bubble_fill: [INK.alpha(0.05), INK.alpha(0.1), INK.alpha(0.14)],
    bubble_shade: SHELL.alpha(0.05),
    bubble_rim: [INK.alpha(0.2), INK.alpha(0.16), INK.alpha(0.42)],
};

/// The roles as light glass.
pub const GLASS_LIGHT: Palette = Palette {
    surface: WHITE.alpha(0.42),
    text_secondary: INK.alpha(0.8),
    text_tertiary: INK.alpha(0.74),
    text_disabled: INK.alpha(0.42),
    accent: ACCENT,
    // White text stays on it under the sheen, which is stronger here.
    accent_fill_hover: Color::rgb(14, 107, 224),
    on_tint_secondary: INK.alpha(0.8),
    fill: INK.alpha(0.045),
    fill_hover: INK.alpha(0.07),
    fill_pressed: INK.alpha(0.09),
    piece: WHITE.alpha(0.8),
    track: INK.alpha(0.14),
    knob: Color::rgb(72, 70, 67),
    rim: INK.alpha(0.1),
    hairline: INK.alpha(0.13),
    focus: ACCENT,
    positive: Color::rgb(6, 84, 36),
    warning: Color::rgb(104, 62, 0),
    negative: Color::rgb(148, 14, 14),
    weekend: Color::rgb(138, 34, 30),
    glass: true,
    ..LIGHT
};

/// The blue of the light set, deeper.
const ACCENT: Color = Color::rgb(0, 66, 152);
