//! What a screen reader is told about the panel, and what it may ask.
//!
//! Every frame the kit draws leaves a record of what is on it. Here that
//! record becomes a [`Tree`] of nodes in the terms of UI Automation, the
//! interface of Windows for screen readers: what kind of control each
//! element is, what it is called, what it holds and what can be done with
//! it. Nothing here calls Windows.

mod control;
mod node;
#[cfg(test)]
pub(crate) mod testing;
mod tree;

pub use control::{Control, Pattern, Patterns, spare_name};
pub use node::{Held, Key, Node, PixelRect};
pub use tree::{Tree, View, root_name};
