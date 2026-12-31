//! The smart layer: the right thing is already there.
//!
//! Everything here is local and pure, except for [`front`], which asks
//! Windows for the app in front, [`document`], which asks Office for the
//! open document, and [`downloads`], which hears of files that finished. The
//! host passes in what it sensed (signals, that app, the time) and gets
//! plain values back. Nothing talks to a network.

pub mod app;
pub mod context;
pub mod counters;
pub mod document;
pub mod downloads;
pub mod front;
pub mod rank;
mod records;
pub mod restraint;

pub use records::ImportError;
