//! Drag and drop with other programs, through OLE.
//!
//! In: a window registered with [`DropRegistration`] takes files and text
//! that are dragged to it, and reports every step to its owner. Out:
//! [`FileDrag`] carries files to Explorer or any other program.
//!
//! Three things hold throughout. OLE is initialised and uninitialised on
//! the thread that uses it, by the values that need it. Every
//! registration is revoked when its value is dropped. And no file is
//! ever moved: the panel answers a drop with "copied" or "linked", and
//! permits only those two when its own files are dragged out, so no
//! program is ever told to delete an original.

mod bound;
mod data;
mod formats;
mod memory;
mod ole;
mod picture;
mod read;
mod source;
mod target;
#[cfg(test)]
mod tests;

pub use ole::Ole;
pub use source::{DragEnd, FileDrag};
pub use target::{DropEvent, DropHandler, DropRegistration, ScreenPoint};
