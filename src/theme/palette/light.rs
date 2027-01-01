//! The light set of colours: for the notch, the panel and the window with
//! the settings alike, when the user wants them light or Windows has apps
//! look so.

use super::{ACCENT_FILL, ACCENT_FILL_HOVER, ACCENT_FILL_PRESSED, Palette};
use crate::theme::Color;
use crate::theme::color::WHITE;

/// Nearly black, with the same warmth as the greys it lies on. Every line
/// and every quiet surface is this ink, thinned.
pub(in crate::theme) const INK: Color = Color::rgb(28, 27, 25);

/// The blue of the dark panel, deep enough to read as text on light grey.
const ACCENT: Color = Color::rgb(0, 84, 186);

/// White cards on a warm light grey, with ink and the same one blue.
pub const LIGHT: Palette = Palette {
    shell: Color::rgb(244, 243, 240),
    // The edge of a white window below it would swallow the panel.
    edge: INK.alpha(0.2),
    side: Color::rgb(235, 233, 229),
    surface: WHITE,
    raised: WHITE,
    raised_rim: INK.alpha(0.16),
    text: INK,
    text_secondary: INK.alpha(0.7),
    text_tertiary: INK.alpha(0.64),
    text_disabled: INK.alpha(0.36),
    accent: ACCENT,
    accent_fill: ACCENT_FILL,
    accent_fill_hover: ACCENT_FILL_HOVER,
    accent_fill_pressed: ACCENT_FILL_PRESSED,
    on_accent: WHITE,
    tint: ACCENT_FILL.alpha(0.14),
    on_tint: INK,
    on_tint_secondary: INK.alpha(0.72),
    fill: INK.alpha(0.05),
    fill_hover: INK.alpha(0.085),
    fill_pressed: INK.alpha(0.13),
    on_fill: INK,
    ink_active: None,
    // White, as the cards: it lies in its groove like one.
    piece: WHITE,
    piece_rim: INK.alpha(0.14),
    track: INK.alpha(0.12),
    track_line: INK.alpha(0.16),
    // White would not show on a groove this light.
    knob: Color::rgb(92, 90, 86),
    rim: INK.alpha(0.09),
    hairline: INK.alpha(0.1),
    focus: ACCENT,
    selection: ACCENT_FILL.alpha(0.26),
    on_selection: INK,
    positive: Color::rgb(14, 106, 50),
    warning: Color::rgb(130, 80, 0),
    negative: Color::rgb(178, 22, 22),
    weekend: Color::rgb(170, 52, 48),
    glow: 0.14,
    glass: false,
};
