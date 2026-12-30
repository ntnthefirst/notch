//! The smart layer: the right thing is already there.
//!
//! Everything here is local and pure, except for [`front`], which asks
//! Windows for the app in front. The host passes in what it sensed
//! (signals, that app, the time) and gets plain values back. Nothing reads
//! a clock or talks to a network.

pub mod app;
pub mod context;
pub mod counters;
pub mod front;
pub mod rank;
mod records;
pub mod restraint;

pub use records::ImportError;
