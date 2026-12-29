//! The black shell of the notch.

pub mod outline;
mod paint;
#[cfg(feature = "dev")]
pub mod scenes;

pub use outline::{Outline, ShellGeometry, outline};
pub use paint::paint;
