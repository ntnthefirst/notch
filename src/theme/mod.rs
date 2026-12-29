//! Design tokens. Drawing and layout code takes every colour, size and curve
//! parameter from here, so the whole panel changes in one place.
//!
//! Each area of the design has its own file in this module.

pub mod color;
pub mod shell;

pub use color::Color;
