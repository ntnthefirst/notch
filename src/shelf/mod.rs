//! The file shelf: a place to put files down in passing, and three
//! targets to drop them on.
//!
//! The shelf only remembers where files are. It never moves, changes,
//! overwrites or deletes one: taking a file off the shelf forgets its
//! path, and a file that has gone is shown as missing until the user
//! takes it off.
//!
//! [`model`], [`select`], [`targets`], [`kind`] and [`payload`] are pure
//! and tested without a disk or a window. [`disk`] looks at files and
//! [`store`] keeps the list in the data folder.
//!
//! The Windows side lives in [`crate::platform::dragdrop`], which takes
//! drops and carries files back out, the latter behind [`carry`], and [`crate::platform::thumbnails`],
//! which gets the pictures of the files.

pub mod carry;
pub mod disk;
pub mod kind;
pub mod model;
pub mod payload;
pub mod select;
pub mod store;
pub mod targets;
