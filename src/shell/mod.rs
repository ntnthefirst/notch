//! The black shell of the notch.

pub mod glass;
pub mod outline;
mod paint;
#[cfg(feature = "dev")]
pub mod scenes;

pub use glass::paint_glass;
pub use outline::{Outline, ShellGeometry, outline};
pub use paint::paint;
