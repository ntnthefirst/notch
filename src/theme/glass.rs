//! The glass look: its colours, and the light on a piece of glass.
//!
//! What lies behind the panel can be anything, a white page as well as a
//! black film. So the tint decides whether text can be read and not the
//! wallpaper: it is dark enough that every pair of text and surface keeps
//! 4.5 to 1 over the lightest backdrop there is. The tests below take the
//! worst of them through it. The same holds for the light glass, which is
//! bright enough instead.

mod light;

pub use light::GLASS_LIGHT;

use super::Color;
use super::color::{SHELL, WHITE};
use super::palette::{DARK, Palette};

/// What glass of one shade is made of, apart from the roles of its
/// palette: what it is tinted with, and the light and the shadow on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glaze {
    /// What the lower part of the open panel is tinted with.
    pub tint: Color,
    /// The tint at the lower edge of the panel itself.
    pub edge_tint: Color,
    /// The light along the edge of the panel: nothing where it leaves the
    /// bezel, and strongest along the bottom.
    pub rim: Color,
    /// The soft glow that falls on a control or a card from the top, and
    /// the shadow along the inside of its lower edge.
    pub sheen: Color,
    pub shade: Color,
    /// The thin line around it, as many times as strong as the rim of the
    /// palette: at the top, halfway, and at the bottom.
    pub rim_steps: [f32; 3],
    /// The bubble behind an icon: clear glass that lies on the plain top of
    /// the panel and has to show by its light alone, in the solid look as
    /// well. What it is filled with at the top, where the glow from above
    /// has run out, and at the bottom.
    pub bubble_fill: [Color; 3],
    /// The shadow inside its lower edge.
    pub bubble_shade: Color,
    /// The thin line around it: at the top, halfway and at the bottom.
    pub bubble_rim: [Color; 3],
}

/// The dark glass. A trace of blue keeps it from looking like a grey film
/// over a dark backdrop.
pub const DARK_GLAZE: Glaze = Glaze {
    tint: Color::rgb(6, 7, 10).alpha(0.88),
    edge_tint: Color::rgb(3, 4, 6).alpha(0.92),
    rim: WHITE.alpha(0.2),
    sheen: WHITE.alpha(0.025),
    shade: SHELL.alpha(0.12),
    rim_steps: [2.6, 0.7, 1.3],
    bubble_fill: [WHITE.alpha(0.24), WHITE.alpha(0.1), WHITE.alpha(0.07)],
    bubble_shade: SHELL.alpha(0.3),
    bubble_rim: [WHITE.alpha(0.72), WHITE.alpha(0.16), WHITE.alpha(0.34)],
};

/// The glass that goes with `palette`.
pub fn glaze(palette: &Palette) -> &'static Glaze {
    if palette.is_light() {
        &light::GLAZE
    } else {
        &DARK_GLAZE
    }
}

/// Down to here, in DIPs from the edge of the screen, the shell is as
/// solid as the bezel. It is the height of the small notch, which is
/// therefore never glass.
pub const FUSE: f32 = super::shell::SMALL_HEIGHT;
/// The length over which the colour of the shell below that runs out into the tint.
pub const FADE: f32 = 48.0;

/// How high the denser tint along the lower edge of the panel reaches.
pub const EDGE: f32 = 18.0;

/// How much glass there has to be, in DIPs, before there is a blur behind
/// it. Less is still so dense that nobody sees through it, and the small
/// notch, which swings past its height for a moment, never has one.
pub const BLUR_FROM: f32 = 8.0;
/// How far the blur stays inside the edge of the panel, in DIPs: under the
/// light along that edge, where nobody sees it end. With this much room its
/// round corners fit inside the smoother ones of the panel.
pub const BLUR_INSET: f32 = 1.0;
/// How far ahead of a shrinking panel the blur is cut, as many times as far
/// as the panel moved in the last frame. A panel that sets off goes about
/// two and a half times as far in the frame after.
pub const BLUR_LEAD: f32 = 2.5;

/// The width of the line along the edge of the panel, in DIPs.
pub const SHELL_RIM_WIDTH: f32 = 1.0;

/// The grain that keeps the glass from looking like a flat film: the side
/// of the tile it is made of, in pixels, and how opaque its lightest
/// specks are.
pub const GRAIN_TILE: u32 = 64;
pub const GRAIN: f32 = 0.012;

/// The glow on a control or a card falls from the top over this share of
/// the height, and never further than this many DIPs.
pub const SHEEN_SHARE: f32 = 0.5;
pub const SHEEN_REACH: f32 = 28.0;
/// The same for the shadow along the inside of the lower edge.
pub const SHADE_SHARE: f32 = 0.3;
pub const SHADE_REACH: f32 = 12.0;
/// Where the glow on a bubble has run out, and where its shadow begins.
pub const BUBBLE_GLOW_ENDS: f32 = 0.5;
pub const BUBBLE_SHADE_FROM: f32 = 0.62;
/// How wide the line around it is, in DIPs, and never less than a pixel.
pub const BUBBLE_RIM_WIDTH: f32 = 1.0;
/// The line around a bubble in a contrast theme, which has no light.
pub const BUBBLE_LINE: f32 = 1.5;

/// The roles as dark glass. Only what lies on the glass itself differs from the
/// solid panel: surfaces let the backdrop through, and what is read on
/// them is lighter, since the glass may be lighter than black.
pub const GLASS: Palette = Palette {
    surface: WHITE.alpha(0.035),
    text_secondary: WHITE.alpha(0.76),
    text_tertiary: WHITE.alpha(0.66),
    text_disabled: WHITE.alpha(0.38),
    accent: ACCENT,
    accent_fill_hover: Color::rgb(14, 107, 224),
    on_tint_secondary: WHITE.alpha(0.76),
    fill: WHITE.alpha(0.055),
    fill_hover: WHITE.alpha(0.085),
    fill_pressed: WHITE.alpha(0.105),
    piece: WHITE.alpha(0.105),
    track: WHITE.alpha(0.16),
    rim: WHITE.alpha(0.1),
    focus: ACCENT,
    negative: Color::rgb(255, 170, 164),
    weekend: Color::rgb(248, 174, 170),
    glass: true,
    ..DARK
};

/// The blue of the dark panel, lighter.
const ACCENT: Color = Color::rgb(144, 200, 255);

#[cfg(test)]
mod tests;
