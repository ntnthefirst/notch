//! The icon family: outline icons drawn by one hand, with a filled drawing
//! for selected states.
//!
//! The drawings are SVG files in `assets/icons`, one per icon, on a grid of
//! 24 units with lines of 1.75. A file `name-fill.svg` is the filled
//! drawing of `name.svg`. The build turns them into the data behind
//! [`Icon`], so nothing reads SVG at run time.
//!
//! [`paint`] draws an icon in a rectangle. The three icons that change
//! shape have a painter of their own that takes a progress from 0 to 1:
//! [`paint_play_pause`], [`paint_check`], and [`paint_struck`] for a slash
//! that is drawn on, as on a microphone that gets muted.

mod data;
mod fit;
pub mod motion;
mod paint;
mod path;
#[cfg(feature = "dev")]
pub mod scenes;
mod snap;

// Painting needs the off-screen renderer of the dev build.
#[cfg(test)]
#[cfg(feature = "dev")]
mod paint_tests;
// The converter of the build, here as well so that its tests run with all
// the others.
#[cfg(test)]
#[path = "../../build/icons/family.rs"]
mod source;
#[cfg(test)]
mod tests;

pub use data::{Glyph, Icon, Stem};
pub use fit::stroke_width;
pub use paint::{paint, paint_check, paint_play_pause, paint_struck};
pub use path::Path;

use crate::theme::icons::SIMPLER_UP_TO_PX;

/// Which drawing of an icon to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Outline,
    /// For selected states. An icon without a filled drawing of its own
    /// shows its outline.
    Filled,
}

impl Style {
    pub const ALL: [Self; 2] = [Self::Outline, Self::Filled];
}

impl Icon {
    /// The drawing to use when the icon is `pixels` high and struck
    /// through: a simpler one for the few that need it when small.
    pub fn struck_at(self, pixels: f32) -> Self {
        if pixels > SIMPLER_UP_TO_PX {
            return self;
        }
        match self {
            Self::BellOff => Self::BellOffSmall,
            Self::CameraOff => Self::CameraOffSmall,
            Self::EyeOff => Self::EyeOffSmall,
            Self::MicrophoneOff => Self::MicrophoneOffSmall,
            Self::WifiOff => Self::WifiOffSmall,
            other => other,
        }
    }

    /// The drawing of the icon in `style`.
    pub const fn glyph(self, style: Style) -> &'static Glyph {
        match style {
            Style::Outline => self.outline(),
            Style::Filled => self.filled(),
        }
    }
}
