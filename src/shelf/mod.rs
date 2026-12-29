//! The file shelf: a place to put files down in passing.
//!
//! The shelf only remembers where files are. It never moves, changes,
//! overwrites or deletes one: taking a file off the shelf forgets its
//! path, and a file that has gone is shown as missing until the user
//! takes it off.
//!
//! Everything here is pure and tested without a disk or a window.

pub mod kind;
pub mod model;
pub mod select;
