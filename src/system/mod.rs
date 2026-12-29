//! The system page: battery, brightness, the app launcher and quick
//! actions for the app in front.
//!
//! Pure models. The host reads Windows through [`crate::platform`], hands
//! in what it found and acts on what comes back. Nothing here reads a
//! clock, polls or touches Windows.

pub mod battery;
pub mod brightness;
pub mod launcher;
pub mod quick;
