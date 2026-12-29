//! A small, strict JSON reader and writer.
//!
//! The app keeps its own files in JSON and, more delicately, edits the
//! settings of other programs. Two things follow from that: objects keep
//! their keys in the order they were written, and numbers keep their exact
//! text. A file that passes through here comes back with nothing lost and
//! nothing reshuffled.
//!
//! Strict means RFC 8259 and nothing more: no comments, no trailing commas,
//! no single quotes, no lone surrogates. One exception is made for a byte
//! order mark in front of the document, which Windows editors still write.
//!
//! Duplicate keys: an object that names the same key twice is rejected.
//! Readers disagree on which of the two counts, so such a file cannot be
//! rewritten without changing what it means to someone.
//!
//! [`patch`] adds entries to a document that belongs to another program
//! and takes exactly those entries out again.

mod error;
mod parse;
pub mod patch;
mod path;
mod value;
mod write;

pub use error::{ErrorKind, ParseError};
pub use parse::{Limits, MAX_BYTES, MAX_DEPTH, parse, parse_bytes, parse_with};
pub use value::{Number, Object, Value};
pub use write::{to_compact, to_pretty};
