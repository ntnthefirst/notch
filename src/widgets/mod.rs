//! Widgets: small cards that a JSON file describes.
//!
//! A widget is data, never code. Whoever writes the file, by hand or
//! through a tool, the validator checks every field of it, and whatever
//! passes can only show text, numbers, bars, rings, lists and charts, open
//! an `https` link, or report a named action.

/// The folder inside the data folder that holds the widget files.
pub const FOLDER: &str = "widgets";

pub mod board;
pub mod host;
pub mod layout;
pub mod local;
pub mod model;
pub mod parse;
pub mod shipped;
pub mod source;
pub mod store;
pub mod template;

#[cfg(test)]
mod schema_tests;
