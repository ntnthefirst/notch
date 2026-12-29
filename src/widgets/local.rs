//! Data sources that need no network.
//!
//! The set is closed: a widget picks one of these by name and cannot add
//! its own.

pub mod checklist;
pub mod countdown;
pub mod system;
