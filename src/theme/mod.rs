//! Design tokens. Drawing and layout code takes every colour, size and curve
//! parameter from here, so the whole panel changes in one place.
//!
//! Each area of the design has its own file in this module.

pub mod ai;
pub mod brand;
pub mod calls;
pub mod clipboard;
pub mod clock;
pub mod color;
pub mod convert;
pub mod edit;
pub mod focus;
pub mod handover;
pub mod icons;
pub mod media;
pub mod motion;
pub mod notes;
pub mod notifications;
pub mod phone;
pub mod reveal;
#[cfg(feature = "dev")]
pub mod scene;
#[cfg(feature = "dev")]
pub mod sheet;
pub mod shelf;
pub mod shell;
pub mod smart;
pub mod system;
pub mod tray;
pub mod widgets;

pub use color::Color;
