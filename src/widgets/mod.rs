//! Widgets: small cards that a JSON file describes.
//!
//! A widget is data, never code. Whoever writes the file, by hand or
//! through a tool, the validator checks every field of it, and whatever
//! passes can only show text, numbers, bars, rings, lists and charts, open
//! an `https` link, or report a named action.

pub mod local;
pub mod model;
pub mod parse;
pub mod source;
pub mod template;
