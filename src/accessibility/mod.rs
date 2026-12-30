//! What a screen reader is told about the panel, and what it may ask.
//!
//! Every frame the kit draws leaves a record of what is on it. Here that
//! record becomes a [`Tree`] of nodes in the terms of UI Automation, the
//! interface of Windows for screen readers: what kind of control each
//! element is, what it is called, what it holds and what can be done with
//! it. Two trees after each other become the [`Change`]s a screen reader
//! needs to keep up, and what it asks for becomes a [`Request`] the panel
//! already knows how to carry out.
//!
//! Nothing here calls Windows. The objects Windows talks to are in
//! [`platform::automation`](crate::platform::automation).

#[cfg(any(test, feature = "dev"))]
mod audit;
mod changes;
mod control;
mod feed;
mod node;
mod request;
#[cfg(test)]
pub(crate) mod testing;
mod tree;

#[cfg(any(test, feature = "dev"))]
pub use audit::{Finding, Problem, audit};
pub use changes::{Change, changes};
pub use control::{Control, Pattern, Patterns, spare_name};
pub use feed::{Feed, Voice};
pub use node::{Held, Key, Node, PixelRect};
pub use request::{Ask, Refusal, Request};
pub use tree::{Tree, View, root_name};
