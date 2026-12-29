//! Widgets: small cards that a JSON file describes.
//!
//! A widget is data, never code. The user or their AI writes a file; the
//! validator in [`parse`] checks every field of it, and whatever passes can
//! only show text, numbers, bars, rings, lists and charts, open an `https`
//! link, or report a named action.

pub mod source;
pub mod template;
