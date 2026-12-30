//! The system page: battery, brightness, the app launcher and quick
//! actions for the app in front.
//!
//! Pure models. The host asks Windows through the ports [`dimmer`],
//! [`meters`] and [`installed`], hands in what it found and acts on what
//! comes back. The models read no clock, poll nothing and touch nothing.

pub mod battery;
pub mod brightness;
pub mod dimmer;
pub mod installed;
pub mod launcher;
pub mod meters;
pub mod quick;
