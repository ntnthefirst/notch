//! The text editing model behind every text field: notes, search fields,
//! calendar entry.
//!
//! Every position is a byte offset into the UTF-8 text, and always lies
//! between two characters as a reader sees them (see [`cluster`]). A
//! renderer that counts in UTF-16 converts with [`units`].

pub mod cluster;
mod marks;
pub mod units;
