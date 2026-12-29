//! The logo: the one-colour mark and the surfaces it is judged on.

use super::Color;

/// The mark on a dark taskbar.
pub const INK_ON_DARK: Color = Color::rgb(255, 255, 255);
/// The mark on a light taskbar. Not pure black: Windows draws its own tray
/// glyphs a shade softer, and the mark should sit among them.
pub const INK_ON_LIGHT: Color = Color::rgb(26, 26, 26);

/// Stands in for a dark taskbar or a dark Explorer window.
pub const DARK_SURFACE: Color = Color::rgb(32, 32, 32);
/// Stands in for a light taskbar or a light Explorer window.
pub const LIGHT_SURFACE: Color = Color::rgb(243, 243, 243);
